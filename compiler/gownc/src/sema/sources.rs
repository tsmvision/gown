// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// The cycle trace adapts go1.27.5 src/cmd/go/internal/load/pkg.go,
// ImportStack.Pkgs and PackageError.Error. See ../llvm/scheduler/LICENSE and PATENTS.

//! Resolve mapped and provider-supplied packages without accessing the filesystem.
use super::*;
use crate::{borrowck, Package, PackageDiagnostic, PackageLoader, PackageResult};

// Bundled packages with records use the same nominal identities, field
// privacy, ownership checks and dependency order as provider-backed code.
// They never consume a provider's source index.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum PackageId {
    Local(usize),
    Bundled(&'static str),
}

impl PackageId {
    fn symbol(self) -> String {
        match self {
            Self::Local(index) => format!("local.{index}"),
            Self::Bundled("encoding/json/v2") => "jsonv2".into(),
            Self::Bundled(path) => {
                // Distinct import paths may share a package declaration. Keep
                // their LLVM symbols distinct even with local import aliases.
                let name = path.rsplit('/').next().unwrap();
                if crate::standard_packages()
                    .any(|other| other != path && other.rsplit('/').next() == Some(name))
                {
                    path.replace('/', "$")
                } else {
                    name.into()
                }
            }
        }
    }

    fn source(self) -> Option<usize> {
        match self {
            Self::Local(index) => Some(index),
            Self::Bundled(_) => None,
        }
    }
}

struct Unit {
    id: Option<PackageId>,
    standard: Option<&'static crate::StandardSource>,
    module: frontend::Module,
    next: usize,
}

fn located(package: Option<usize>, diagnostic: crate::Diagnostic) -> PackageDiagnostic {
    PackageDiagnostic {
        package,
        diagnostic,
    }
}

fn report_for(
    id: Option<PackageId>,
    standard: Option<&'static crate::StandardSource>,
) -> impl Fn(crate::Diagnostic) -> PackageDiagnostic + Copy {
    move |mut error| {
        error.standard = error.standard.or(standard);
        if error.standard.is_some() {
            return error.into();
        }
        located(id.and_then(PackageId::source), error)
    }
}

pub(crate) fn valid_path(path: &str) -> bool {
    crate::stdlib::lookup(path).is_none()
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}

struct Exports {
    constants: Vec<(String, constants::Constant)>,
    types: Vec<(String, Ty)>,
    functions: Vec<(String, Signature)>,
    variadic: Vec<String>,
    generics: Vec<(String, Generic)>,
}

pub(super) fn public(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

// A private symbol prefix separates packages even when their short names
// coincide. Rewrite references in direct calls and in callback arguments.
fn qualify(functions: &mut [Function], table: &mut Table, prefix: &str) -> Exports {
    // Receiver methods already contain the graph-wide nominal record ID.
    let names: HashSet<_> = functions
        .iter()
        .filter(|f| !f.name.starts_with("method."))
        .map(|f| f.name.clone())
        .collect();
    let rename = |name: &mut String| {
        // In io/fs, expose a checked uint32 conversion with the same
        // spelling as the type. Keep the two names distinct inside fs.
        if prefix == "fs" && name == "fileMode" {
            *name = "fs.FileMode".into();
        } else if names.contains(name) {
            *name = format!("{prefix}.{name}");
        } else if prefix == "time"
            && matches!(name.as_str(), "parseWithFields" | "formatParseError")
        {
            *name = format!("time.{name}");
        } else if prefix == "strings" && name == "builderText" {
            *name = "internal.decodedText".into();
        } else if matches!(
            (prefix, name.as_str()),
            ("strings", "checkString") | ("jsontext", "checkWidth")
        ) {
            *name = "internal.checkSlice".into();
        } else if matches!(
            (prefix, name.as_str()),
            ("maphash", "seedWord" | "checkSeed")
                | ("list", "newIdentity")
                | (
                    "testing",
                    "invokeCleanup" | "testContext" | "cancelTestContext"
                )
        ) {
            *name = format!("internal.{prefix}.{name}");
        }
    };
    let mut exports = Exports {
        constants: table
            .constants
            .drain()
            .filter(|(name, _)| public(name))
            .map(|(name, value)| (format!("{prefix}.{name}"), value))
            .collect(),
        types: table
            .types
            .drain()
            .filter(|(name, ty)| {
                public(name)
                    && !name.contains('.')
                    && (ty.record_id().is_some() || matches!(ty, Ty::Interface(_)))
            })
            .map(|(name, ty)| (format!("{prefix}.{name}"), ty))
            .collect(),
        functions: Vec::new(),
        variadic: table
            .variadic
            .drain()
            .filter(|name| public(name))
            .map(|name| format!("{prefix}.{name}"))
            .collect(),
        generics: table
            .generics
            .iter()
            .filter(|(name, _)| public(name))
            .map(|(name, generic)| (format!("{prefix}.{name}"), generic.clone()))
            .collect(),
    };
    // Method symbols include a package-independent record ID. Keep their
    // constraints alongside the signatures when the package scope changes.
    table.generics.retain(|name, _| name.starts_with("method."));
    for f in functions {
        let visible = public(&f.name) || (prefix == "fs" && f.name == "fileMode");
        rename(&mut f.name);
        if visible {
            exports.functions.push((
                f.name.clone(),
                Signature {
                    args: f.locals[..f.params]
                        .iter()
                        .map(|p| (p.mode, p.ty))
                        .collect(),
                    ret: f.ret.clone(),
                },
            ));
        }
        for inst in &mut f.code {
            if let Action::Launch(target, _)
            | Action::AfterFunc(_, _, target, _)
            | Action::PushDefer(_, target, _) = &mut inst.op
            {
                rename(target);
            }
            if let Action::Call(_, target, args) = &mut inst.op {
                rename(target);
                for arg in args {
                    if let Argument::Function(name) = arg {
                        rename(name);
                    }
                }
            }
        }
    }
    exports
}

fn local_module(path: &str, sources: &[&str]) -> Result<frontend::Module> {
    let module = frontend::parse_files(sources, true)?;
    if module.package != crate::stdlib::package_name(path) || module.package == "main" {
        return Err(module
            .package_at
            .error(
                "E101",
                format!(
                    "package '{}' does not match import '{}'",
                    module.package, path
                ),
            )
            .help("use the final import path component as the library package name"));
    }
    for f in &module.functions {
        if f.linkage != Linkage::Internal {
            return Err(f.at.error("E301", "declare C symbols in the entry file"));
        }
    }
    Ok(module)
}

fn assets(
    module: &mut frontend::Module,
    package: Option<&str>,
    loader: &mut Option<&mut dyn PackageLoader>,
) -> Result<()> {
    use frontend::embed::{Files, Kind};
    let mut seen = HashMap::new();
    for binding in &mut module.embeds {
        let at = binding.at;
        if let Some(first) = seen.insert(&binding.name, at) {
            return Err(at
                .error("E101", "duplicate embedded variable")
                .note(first, "first declaration"));
        }
        let provider = loader
            .as_deref_mut()
            .ok_or_else(|| at.error("E101", "no embedded file provider"))?;
        let mut names = std::collections::BTreeSet::new();
        for pattern in std::mem::take(&mut binding.paths) {
            let path = &pattern.text;
            let matches = provider
                .match_assets(package, &pattern)
                .map_err(|e| at.error("E101", format!("cannot embed '{path}': {e}")))?;
            if matches.is_empty() {
                return Err(at.error("E101", format!("no files match embedded pattern '{path}'")));
            }
            for name in matches {
                if !pattern.accepts(&name) {
                    return Err(at.error(
                        "E101",
                        format!("invalid file '{name}' for embedded pattern '{path}'"),
                    ));
                }
                names.insert(name);
            }
        }
        if binding.kind != Kind::Files && names.len() != 1 {
            return Err(at.error(
                "E102",
                "embedded strings and byte slices require one matching file",
            ));
        }
        let mut files = Vec::with_capacity(names.len());
        for name in names {
            let bytes = provider
                .load_asset(package, &name)
                .map_err(|e| at.error("E101", format!("cannot embed '{name}': {e}")))?;
            if binding.kind == Kind::Text
                && (bytes.contains(&0) || std::str::from_utf8(&bytes).is_err())
            {
                return Err(at
                    .error("E102", format!("'{name}' contains invalid UTF-8 or NUL"))
                    .help("embed binary data as []byte"));
            }
            files.push((name, bytes));
        }
        binding.data = Some(std::rc::Rc::new(Files(files)));
    }
    Ok(())
}

fn order(
    mut root: frontend::Module,
    paths: &mut HashMap<String, PackageId>,
    profile: Profile,
    packages: &[Package<'_>],
    mut loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<Vec<Unit>> {
    // An explicit stack keeps dependency depth independent of the Rust stack.
    // Only reachable sources are compiled. A diamond shares one checked body.
    assets(&mut root, None, &mut loader).map_err(|e| located(None, e))?;
    let mut stack = vec![Unit {
        id: None,
        standard: None,
        module: root,
        next: 0,
    }];
    let mut next_source = packages.len();
    let mut active = HashSet::new();
    let mut visited = HashSet::new();
    let mut ordered = Vec::new();
    while let Some(unit) = stack.last_mut() {
        if let Some(import) = unit.module.imports.get(unit.next) {
            unit.next += 1;
            let path = import.path.as_str();
            let parent = report_for(unit.id, unit.standard);
            let known = paths.get(path).copied();
            if let Some(id) = known {
                if visited.contains(&id) {
                    continue;
                }
                if active.contains(&id) {
                    // Every active frame has just advanced past the import
                    // leading to the next frame, including the closing edge.
                    let at = import.at;
                    let chain = stack
                        .iter()
                        .map(|frame| frame.module.imports[frame.next - 1].path.as_str())
                        .collect::<Vec<_>>()
                        .join(" -> ");
                    return Err(parent(at.error("E101", format!("import cycle through {chain}"))
                            .help("remove this dependency or move shared functions into a separate package"),
                    ));
                }
            }
            let (id, files, standard) = if let Some(PackageId::Local(index)) = known {
                // Every dynamically loaded package is already active or visited.
                (PackageId::Local(index), vec![packages[index].source], None)
            } else if let Some((import_path, Some(source))) =
                crate::stdlib::source_for(path, profile)
            {
                if matches!(path, "hash/maphash" | "time" | "testing") && profile != Profile::Std {
                    return Err(parent(
                        import
                            .at
                            .error("E302", format!("{path} requires the std profile")),
                    ));
                }
                if profile == Profile::Core {
                    return Err(parent(
                        import
                            .at
                            .error("E302", format!("{path} requires alloc or std")),
                    ));
                }
                let id = PackageId::Bundled(import_path);
                paths.insert(path.to_owned(), id);
                (id, vec![source.joined], Some(source))
            } else {
                let Some(provider) = loader.as_deref_mut() else { continue };
                if crate::stdlib::lookup(path).is_some() {
                    continue;
                }
                if !valid_path(path) {
                    return Err(parent(import.at.error("E101", "invalid local import path")));
                }
                let files = provider.load_files(path).map_err(|reason| {
                    parent(
                        import
                            .at
                            .error("E101", format!("cannot load package '{path}': {reason}")),
                    )
                })?;
                let id = PackageId::Local(next_source);
                next_source += 1;
                paths.insert(path.to_owned(), id);
                (id, files, None)
            };
            active.insert(id);
            let report = report_for(Some(id), standard);
            let mut module = local_module(path, &files).map_err(report)?;
            assets(&mut module, Some(path), &mut loader).map_err(report)?;
            stack.push(Unit {
                id: Some(id),
                standard,
                module,
                next: 0,
            });
            continue;
        }

        let unit = stack.pop().unwrap();
        if let Some(id) = unit.id {
            active.remove(&id);
            visited.insert(id);
        }
        ordered.push(unit);
    }
    Ok(ordered)
}

pub(crate) fn lower(
    root: frontend::Module,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
    flags: Option<(crate::TestFlags, &str)>,
) -> PackageResult<crate::mir::Program> {
    let mut paths = HashMap::new();
    for (id, package) in packages.iter().enumerate() {
        let error = |message| located(Some(id), Span { line: 1, column: 1 }.error("E101", message));
        if !valid_path(package.path) {
            return Err(error(format!(
                "invalid or reserved local package path '{}'",
                package.path
            )));
        }
        if paths
            .insert(package.path.to_owned(), PackageId::Local(id))
            .is_some()
        {
            return Err(error(format!(
                "duplicate local package mapping '{}'",
                package.path
            )));
        }
    }
    let ordered = order(root, &mut paths, options.profile, packages, loader)?;
    // Reserve host entry points only for the packages that link them.
    // Check dependencies as well as the top-level application's imports.
    let imports = |path: &str| {
        ordered
            .iter()
            .any(|u| u.module.imports.iter().any(|imp| imp.path == path))
    };
    let embed_tzdata = imports("time/tzdata");
    let log = imports("log");
    let file_devices = cfg!(windows) && imports("path/filepath");
    let environment = imports("os");
    for unit in &ordered {
        for f in &unit.module.functions {
            if f.linkage == Linkage::Internal {
                continue;
            }
            let owner = match f.name.as_str() {
                "write" | "_write" if log => "the log writer",
                "RtlIsDosDeviceName_U" if file_devices => "path/filepath",
                "getenv" | "strlen" if environment && !cfg!(windows) => "os",
                "WideCharToMultiByte"
                | "MultiByteToWideChar"
                | "GetEnvironmentVariableW"
                | "GetTempPathW"
                    if environment && cfg!(windows) =>
                {
                    "os"
                }
                _ => continue,
            };
            return Err(report_for(unit.id, unit.standard)(
                f.at.error("E301", format!("'{}' is reserved by {owner}", f.name)),
            ));
        }
    }
    // Allocate one immutable width table before lowering. Its rows follow
    // dependency order and are shared by all MIR bodies, including adapters.
    let mut table = Table {
        record_fields: record_widths(ordered.iter().flat_map(|u| {
            let package = match u.id {
                Some(PackageId::Bundled(name)) => Some(name),
                _ => None,
            };
            u.module.records.iter().map(move |record| (package, record))
        })),
        ..Table::default()
    };
    let mut exports: HashMap<PackageId, Exports> = HashMap::new();
    let mut linked = HashSet::new();
    let mut view_bounds = HashMap::new();
    let mut result = Vec::new();
    let mut initializers = Vec::new();
    for Unit {
        id,
        standard,
        mut module,
        ..
    } in ordered
    {
        let report = report_for(id, standard);
        let module_at = module.package_at;
        table.test_driver = flags.is_some() && id.is_none();
        if id == Some(PackageId::Bundled("testing")) {
            if let Some((flags, name)) = flags {
                flags.configure(&mut module, name);
            }
        }
        table.options = Options {
            library: id.is_some() || options.library,
            ..options
        };
        // Types, imports and free functions are file-local. Only operations
        // indexed by an already resolved nominal identity survive a file.
        table.record_base = table.fields.len();
        table.packages.clear();
        table.bundled_fs = id == Some(PackageId::Bundled("io/fs"));
        if id == Some(PackageId::Bundled("archive/tar")) {
            table.packages.insert("tar".into(), "tar".into());
        }
        if id == Some(PackageId::Bundled("archive/zip")) {
            table.packages.insert("zip".into(), "zip".into());
        }
        if table.bundled_fs {
            table.packages.insert("fs".into(), "fs".into());
        }
        table.text_constants.clear();
        table.embeds.clear();
        table.local_imports.clear();
        table.function_sites.clear();
        table.workers.clear();
        table.c_imports.clear();
        table.variadic.clear();
        table
            .functions
            // Imported APIs can return a context without a direct context import.
            .retain(|name, _| name.starts_with("method.") || name.starts_with("context.Context."));
        for import in &module.imports {
            if let Some(&child) = paths.get(import.path.as_str()) {
                // These packages combine nominal record exports with compiler
                // services. Keep both in the same namespace, even via aliases.
                if !matches!(child, PackageId::Bundled("strings" | "time")) {
                    table
                        .local_imports
                        .insert(import.path.clone(), child.symbol());
                }
                let exported = &exports[&child];
                table.types.extend(exported.types.iter().cloned());
                for (name, value) in &exported.constants {
                    table.constants.insert(
                        name.clone(),
                        constants::Constant {
                            at: import.at,
                            ..*value
                        },
                    );
                }
                table.variadic.extend(exported.variadic.iter().cloned());
                for (name, signature) in &exported.functions {
                    table.function_sites.insert(name.clone(), import.at);
                    table.workers.insert(name.clone());
                    table.functions.insert(name.clone(), signature.clone());
                }
                for (name, generic) in &exported.generics {
                    // Related locations must belong to the caller's source.
                    table.generics.insert(
                        name.clone(),
                        Generic {
                            at: import.at,
                            ..generic.clone()
                        },
                    );
                }
            }
        }
        let bundled = table
            .import(
                std::mem::take(&mut module.imports),
                !module.records.is_empty(),
            )
            .map_err(report)?;
        // Only the relevant bundled package can access these primitives.
        // Local packages with a matching last path component stay isolated.
        if id == Some(PackageId::Bundled("archive/zip")) {
            import_flate_state(
                &mut table,
                &bundled,
                &[
                    "flate.initReader",
                    "flate.inflate",
                    "flate.initWriter",
                    "flate.write",
                    "flate.finish",
                ],
            );
        }
        if id == Some(PackageId::Bundled("hash/maphash")) {
            let word = Integer::Uint64.ty();
            table.register("seedWord", &[], &[word]);
            table.register("checkSeed", &[(Mode::Value, word)], &[]);
        }
        if id == Some(PackageId::Bundled("testing")) {
            table.register("invokeCleanup", &[(Mode::Value, Ty::INT)], &[]);
            table.register("testContext", &[(Mode::Unique, Ty::INT)], &[Ty::Context]);
            table.register("cancelTestContext", &[(Mode::Shared, Ty::INT)], &[]);
        }
        if id == Some(PackageId::Bundled("container/list")) {
            table.register("newIdentity", &[], &[Integer::Uint64.ty()]);
        }
        if id == Some(PackageId::Bundled("encoding/json/jsontext"))
            && options.profile == Profile::Std
        {
            table.register("checkWidth", &[(Mode::Value, Ty::Bool)], &[]);
        }
        if id == Some(PackageId::Bundled("time")) {
            // Only the bundled time record can call the private parse bridges.
            table.types.insert("Time".into(), Ty::Instant);
            table.types.insert("Location".into(), Ty::Location);
            let text = (Mode::Shared, Ty::String);
            table.register("formatParseError", &[text; 5], &[Ty::String]);
            table.register(
                "parseWithFields",
                &[
                    text,
                    text,
                    (Mode::Value, Ty::Location),
                    (Mode::Value, Ty::Bool),
                ],
                &[
                    Ty::Instant,
                    Ty::String,
                    Ty::String,
                    Ty::String,
                    Ty::String,
                    Ty::String,
                    Ty::Error,
                ],
            );
        }
        if id == Some(PackageId::Bundled("strings")) {
            table.register("checkString", &[(Mode::Value, Ty::Bool)], &[]);
            table.register(
                "builderText",
                &[(Mode::Shared, Ty::Buffer(Element::Byte))],
                &[Ty::String],
            );
        }
        let mut functions =
            lower_declarations(module, &mut table, &bundled, &result).map_err(report)?;
        for mut f in bundled {
            f.source = None;
            if linked.insert(f.name.clone()) {
                borrowck::check(&f, &view_bounds).map_err(report_for(None, f.standard))?;
                result.push(f);
            }
        }
        let starts = functions
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.name.starts_with("init.").then_some(i))
            .collect::<Vec<_>>();
        if let Some(id) = id {
            // Keep the nominal identities even when a helper is reached
            // through a package that does not itself import testing.
            if id == PackageId::Bundled("testing") {
                table.testing = table.types.get("T").copied();
                table.testing_tb = table.types.get("TB").copied();
            }
            exports.insert(id, qualify(&mut functions, &mut table, &id.symbol()));
        }
        for index in starts {
            initializers.push(functions[index].name.clone());
        }
        if id.is_none() && !options.library {
            let main = functions.iter_mut().find(|f| f.name == "main").unwrap();
            // Insert before labels. Branches within main must never re-run setup.
            if !initializers.is_empty() {
                let at = module_at;
                main.code.splice(
                    ..0,
                    initializers.drain(..).map(|name| Instruction {
                        at,
                        op: Action::Call(vec![], name, vec![]),
                    }),
                );
            }
        }
        test_exit::validate(&functions, table.test_stops.get_mut()).map_err(report)?;
        borrowck::collect_subranges(&functions, &mut view_bounds);
        for f in &mut functions {
            f.standard = f.standard.or(standard);
            borrowck::check(f, &view_bounds).map_err(report_for(id, f.standard))?;
            if id.is_some() || f.name.starts_with("json.") || f.name.starts_with("jsonv2.") {
                f.source = None;
            }
        }
        result.extend(functions);
    }
    for mut f in http::transport(&result, options).map_err(|e| located(None, e))? {
        if linked.insert(f.name.clone()) {
            f.source = None;
            borrowck::check(&f, &view_bounds).map_err(report_for(None, f.standard))?;
            result.push(f);
        }
    }
    cmp::retain_reducers(&mut result);
    let test_helpers = match (table.track_helpers.get(), table.testing, table.testing_tb) {
        (true, Some(state), Some(interface)) => Some(crate::mir::TestHelpers {
            state,
            interface,
            entry: flags.map_or("", |(_, name)| name).into(),
        }),
        _ => None,
    };
    Ok(crate::mir::Program {
        functions: result,
        embed_tzdata,
        test_helpers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_standard_sources_take_precedence_over_the_importer() {
        let os = crate::stdlib::standard_source!("os/file.gown", "os/env.gown");
        let start = crate::source_lines(include_str!("../../../../src/os/file.gown")) + 1;
        let mut error = Span {
            line: start,
            column: 4,
        }
        .error("E102", "type conflict");
        error.standard = Some(os);
        let bundled = crate::stdlib::lookup("io/ioutil").unwrap().1;
        for (parent, source) in [
            (Some(PackageId::Bundled("io/ioutil")), bundled),
            (Some(PackageId::Local(3)), None),
            (None, None),
        ] {
            let report = report_for(parent, source)(error.clone());
            assert_eq!(report.package, None);
            let d = report.diagnostic;
            let (path, _, pos) = d.standard.unwrap().location(d.span);
            assert_eq!((path, pos.line, pos.column), ("src/os/env.gown", 1, 4));
        }
    }

    #[test]
    fn bundled_errors_keep_source_coordinates_without_using_loader_indices() {
        let source = crate::stdlib::lookup("embed").unwrap().1.unwrap();
        let line = crate::source_lines(include_str!("../../../../src/embed/embed.gown")) + 1;
        let at = Span { line, column: 3 };
        let error = at
            .error("E201", "conflicting loan")
            .note(Span { line: 1, column: 1 }, "first");
        let report = report_for(Some(PackageId::Bundled("embed")), Some(source))(error.clone());
        assert_eq!(report.package, None);
        let files = report.diagnostic.standard.unwrap();
        let (path, _, pos) = files.location(report.diagnostic.span);
        assert_eq!((path, pos.line, pos.column), ("src/embed/open.gown", 1, 3));
        assert_eq!(
            files.location(report.diagnostic.related[0].0).0,
            "src/embed/embed.gown"
        );
        let local = report_for(Some(PackageId::Local(2)), None)(error.clone());
        assert_eq!(local.package, Some(2));
        assert!(local.diagnostic.standard.is_none());
        let entry = report_for(None, None)(error);
        assert_eq!(entry.package, None);
        assert!(entry.diagnostic.standard.is_none());
    }
}
