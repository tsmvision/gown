//! Resolve explicitly supplied packages without accessing the filesystem.
use super::*;
use crate::{borrowck, Package, PackageDiagnostic, PackageResult};

struct Unit {
    id: Option<usize>,
    module: frontend::Module,
    next: usize,
}

fn located(package: Option<usize>, diagnostic: crate::Diagnostic) -> PackageDiagnostic {
    PackageDiagnostic {
        package,
        diagnostic,
    }
}

fn valid_path(path: &str) -> bool {
    !matches!(
        path,
        "cmp"
            | "database/sql"
            | "context"
            | "net/http"
            | "net/http/httptest"
            | "bufio"
            | "io"
            | "os"
            | "fmt"
            | "errors"
            | "encoding/json"
            | "bytes"
            | "slices"
    ) && path.split('/').all(|part| {
        !matches!(part, "" | "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

struct Exports {
    functions: Vec<(String, Signature)>,
    generics: Vec<(String, Generic)>,
}

fn public(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

// A private symbol prefix separates packages even when their short names
// coincide. Rewrite references in direct calls and in callback arguments.
fn qualify(
    functions: &mut [Function],
    generics: HashMap<String, Generic>,
    prefix: &str,
) -> Exports {
    let names: HashSet<_> = functions.iter().map(|f| f.name.clone()).collect();
    let rename = |name: &mut String| {
        if names.contains(name) {
            *name = format!("{prefix}.{name}");
        }
    };
    let mut exports = Exports {
        functions: Vec::new(),
        generics: generics
            .into_iter()
            .filter(|(name, _)| public(name))
            .map(|(name, generic)| (format!("{prefix}.{name}"), generic))
            .collect(),
    };
    for f in functions {
        let visible = public(&f.name);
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

fn local_module(package: Package<'_>) -> Result<frontend::Module> {
    let module = frontend::parse(package.source, true)?;
    if Some(module.package.as_str()) != package.path.rsplit('/').next() || module.package == "main"
    {
        return Err(module
            .package_at
            .error(
                "E101",
                format!(
                    "package '{}' does not match import '{}'",
                    module.package, package.path
                ),
            )
            .help("use the final import path component as the library package name"));
    }
    // Until record identities span packages, allowing a dependency to
    // introduce a record could confuse two independent nominal IDs.
    if let Some(r) = module.records.first() {
        return Err(r.at.error(
            "E102",
            "local package record declarations require cross-package type identities",
        ));
    }
    for f in &module.functions {
        if f.linkage != Linkage::Internal {
            return Err(f.at.error("E301", "declare C symbols in the entry file"));
        }
    }
    Ok(module)
}

pub(crate) fn lower(
    root: frontend::Module,
    options: Options,
    packages: &[Package<'_>],
) -> PackageResult<Vec<Function>> {
    let mut paths = HashMap::new();
    for (id, package) in packages.iter().enumerate() {
        let error = |message| located(Some(id), Span { line: 1, column: 1 }.error("E101", message));
        if !valid_path(package.path) {
            return Err(error(format!(
                "invalid or reserved local package path '{}'",
                package.path
            )));
        }
        if paths.insert(package.path, id).is_some() {
            return Err(error(format!(
                "duplicate local package mapping '{}'",
                package.path
            )));
        }
    }

    // An explicit stack keeps dependency depth independent of the Rust stack.
    // Only reachable sources are compiled. A diamond shares one checked body.
    let mut stack = vec![Unit {
        id: None,
        module: root,
        next: 0,
    }];
    let mut active = HashSet::new();
    let mut exports: HashMap<usize, Exports> = HashMap::new();
    let mut linked = HashSet::new();
    let mut result = Vec::new();
    while let Some(unit) = stack.last_mut() {
        if let Some(import) = unit.module.imports.get(unit.next) {
            unit.next += 1;
            let Some(&id) = paths.get(import.path.as_str()) else { continue };
            if exports.contains_key(&id) {
                continue;
            }
            if !active.insert(id) {
                return Err(located(unit.id, import.at.error("E101", format!("import cycle through '{}'", import.path))
                    .help("remove this dependency or move shared functions into a separate package")));
            }
            let module = local_module(packages[id]).map_err(|e| located(Some(id), e))?;
            stack.push(Unit {
                id: Some(id),
                module,
                next: 0,
            });
            continue;
        }

        let Unit { id, mut module, .. } = stack.pop().unwrap();
        let report = |e| located(id, e);
        let mut table = Table {
            options: Options {
                library: id.is_some() || options.library,
                ..options
            },
            ..Table::default()
        };
        for import in &module.imports {
            if let Some(&child) = paths.get(import.path.as_str()) {
                table
                    .local_imports
                    .insert(import.path.clone(), format!("local.{child}"));
                let exported = &exports[&child];
                table.functions.extend(exported.functions.iter().cloned());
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
        let Declarations {
            bodies: mut functions,
            generics,
        } = lower_declarations(module, table, &bundled).map_err(report)?;
        for f in bundled {
            if linked.insert(f.name.clone()) {
                borrowck::check(&f).map_err(report)?;
                result.push(f);
            }
        }
        for f in &functions {
            borrowck::check(f).map_err(report)?;
        }
        if let Some(id) = id {
            exports.insert(
                id,
                qualify(&mut functions, generics, &format!("local.{id}")),
            );
            active.remove(&id);
        }
        result.extend(functions);
    }
    Ok(result)
}
