#![forbid(unsafe_code)]
mod cli;
mod diagnostics;
mod distribution;
mod format;
mod output;
mod project;
mod testing;
use output::Output;
use project::{PackageRoot, Sources};
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        for n in 0..100 {
            let p = env::temp_dir().join(format!("gown-{}-{n}", std::process::id()));
            let mut b = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            match b.create(&p) {
                Ok(_) => return Ok(Self(p)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "temporary directory busy",
        ))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn link(temp: &Scratch, ir: &str) -> Result<PathBuf, String> {
    let input = temp.0.join("program.ll");
    let exe = temp.0.join(format!("program{}", env::consts::EXE_SUFFIX));
    fs::write(&input, ir).map_err(|e| e.to_string())?;
    let clang = env::var_os("GOWN_CLANG").unwrap_or_else(|| "clang".into());
    let mut linker = Command::new(clang);
    linker
        .args([
            if ir.lines().any(|line| line.starts_with("!llvm.dbg.cu =")) {
                "-O0"
            } else {
                "-O2"
            },
            "-Wno-override-module",
            "-x",
            "ir",
        ])
        .arg(&input)
        .arg("-o")
        .arg(&exe);
    if ir
        .lines()
        .any(|s| s == "declare void @gown_task_submit(ptr, ptr, i32)")
    {
        let pool = temp.0.join("scheduler.c");
        fs::write(&pool, gownc::TASK_RUNTIME).map_err(|e| e.to_string())?;
        linker.args(["-x", "c"]).arg(pool);
        if cfg!(unix) {
            linker.arg("-pthread");
        }
    }
    if ir
        .lines()
        .any(|s| s.starts_with("declare ptr @gown_net_open("))
    {
        let network = temp.0.join("net.c");
        fs::write(&network, gownc::NET_RUNTIME).map_err(|e| e.to_string())?;
        linker.args(["-x", "c"]).arg(network);
        #[cfg(windows)]
        linker.arg("-lws2_32");
    }
    // The IR calls printf by name, bypassing the inline MSVC stdio headers.
    #[cfg(all(windows, target_env = "msvc"))]
    linker.args(["-Xlinker", "legacy_stdio_definitions.lib"]);
    let status = linker
        .status()
        .map_err(|e| format!("failed to start Clang: {e}. Install the platform linker and Clang or set GOWN_CLANG to its executable"))?;
    if !status.success() {
        return Err(format!("Clang failed ({status}). Check the native linker and SDK for this host or set GOWN_CLANG"));
    }
    Ok(exe)
}

fn compile(file: &Path, ir: &str, run: bool, output: Option<&str>) -> Result<u8, String> {
    let temp = Scratch::new().map_err(|e| e.to_string())?;
    let exe = link(&temp, ir)?;
    if run {
        let status = Command::new(exe).status().map_err(|e| e.to_string())?;
        return Ok(status.code().unwrap_or(1) as u8);
    }
    let out = match output {
        Some(path) => PathBuf::from(path),
        None => {
            let dir;
            let mut name = if file.is_dir() {
                dir = file.canonicalize().map_err(|e| e.to_string())?;
                dir.file_name()
            } else {
                file.file_stem()
            }
            .ok_or("invalid file name")?
            .to_owned();
            name.push(env::consts::EXE_SUFFIX);
            PathBuf::from("build").join(name)
        }
    };
    if output.is_none() {
        fs::create_dir_all("build").map_err(|e| e.to_string())?;
    }
    // No overwrites, including existing symbolic links and the input source.
    let mut stream = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&out)
        .map_err(|e| format!("{}: {e} (choose a fresh -o path)", out.display()))?;
    let copy = || -> io::Result<()> {
        let mut src = fs::File::open(exe)?;
        io::copy(&mut src, &mut stream)?;
        stream.set_permissions(src.metadata()?.permissions())
    };
    if let Err(e) = copy() {
        let _ = fs::remove_file(&out);
        return Err(e.to_string());
    }
    Ok(0)
}
fn render(filename: &str, source: &str, error: gownc::Diagnostic) -> String {
    render_at(filename, source, error, None)
}
fn render_files(files: &Sources, error: gownc::Diagnostic) -> String {
    diagnostic_files(files, error, false)
}
fn diagnostic_files(
    files: &dyn diagnostics::Locations,
    mut error: gownc::Diagnostic,
    json: bool,
) -> String {
    let (filename, source, at) = files.location(error.span);
    error.span = at;
    // Ownership diagnostics can also name a use in the explanation.
    // All of these uses belong to the function in the primary file.
    if matches!(error.code, "E201" | "E202" | "E203") {
        if let Some((prefix, rest)) = error.message.rsplit_once(" line ") {
            let end = rest.bytes().take_while(u8::is_ascii_digit).count();
            if let Ok(line) = rest[..end].parse() {
                let (_, _, local) = files.location(gownc::Span { line, column: 1 });
                error.message = format!("{prefix} line {}{}", local.line, &rest[end..]);
            }
        }
    }
    if json {
        return diagnostics::render(filename, &error, Some(files));
    }
    render_at(filename, source, error, Some(files))
}
fn render_at(
    filename: &str,
    source: &str,
    error: gownc::Diagnostic,
    files: Option<&dyn diagnostics::Locations>,
) -> String {
    use std::fmt::Write;
    let mut out = format!("{filename}:{error}");
    let excerpt = |out: &mut String, source: &str, at: gownc::Span| {
        let Some(line) = source.split('\n').nth(at.line.saturating_sub(1)) else { return };
        let line = line.strip_suffix('\r').unwrap_or(line);
        // Locations are UTF-8 byte columns. Preserve tabs in the pointer line.
        let Some(before) = line.get(..at.column.saturating_sub(1)) else { return };
        let padding: String = before
            .chars()
            .map(|ch| if ch == '\t' { ch } else { ' ' })
            .collect();
        let safe: String = line
            .chars()
            .map(|ch| {
                if ch.is_control() && ch != '\t' {
                    '�'
                } else {
                    ch
                }
            })
            .collect();
        let width = at.line.to_string().len();
        write!(
            out,
            "\n  {} | {safe}\n  {:width$} | {padding}^",
            at.line, ""
        )
        .unwrap();
    };
    excerpt(&mut out, source, error.span);
    for (at, note) in error.related {
        let (filename, source, at) = files.map_or((filename, source, at), |f| f.location(at));
        write!(out, "\nnote: {filename}:{}:{}: {note}", at.line, at.column).unwrap();
        excerpt(&mut out, source, at);
    }
    if let Some(help) = error.help {
        write!(out, "\nhelp: {help}").unwrap();
    }
    out
}

fn read_source(filename: &str) -> Result<String, String> {
    let path = Path::new(filename);
    let bytes = fs::read(path).map_err(|e| format!("{filename}: {e}"))?;
    String::from_utf8(bytes).map_err(|bad| {
        let offset = bad.utf8_error().valid_up_to();
        let prefix = &bad.as_bytes()[..offset];
        let line = prefix.iter().filter(|&&b| b == b'\n').count() + 1;
        let column = prefix
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(offset + 1, |i| offset - i);
        let error = gownc::Diagnostic {
            standard: None,
            span: gownc::Span { line, column },
            code: "E001",
            message: format!(
                "invalid UTF-8 sequence starting with byte 0x{:02X}",
                bad.as_bytes()[offset]
            ),
            related: vec![],
            help: Some("save the source file as UTF-8".into()),
        };
        render(filename, &String::from_utf8_lossy(bad.as_bytes()), error)
    })
}

fn exact_version(version: &str) -> bool {
    let Some(version) = version.strip_prefix('v') else { return false };
    let mut parts = version.split('.');
    for _ in 0..3 {
        let Some(part) = parts.next() else { return false };
        if part.is_empty()
            || (part.len() > 1 && part.starts_with('0'))
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return false;
        }
    }
    parts.next().is_none()
}

fn diagnose(
    error: gownc::PackageDiagnostic,
    entry: &Sources,
    sources: &[(&str, &str, String)],
    root: &mut Option<PackageRoot>,
    json: bool,
) -> String {
    if let Some(message) = root.as_mut().and_then(|r| r.source_error.take()) {
        return message;
    }
    if let Some(standard) = error.diagnostic.standard {
        return diagnostic_files(standard, error.diagnostic, json);
    }
    match error.package {
        None => diagnostic_files(entry, error.diagnostic, json),
        Some(id) if json && id < sources.len() => {
            diagnostics::render(sources[id].1, &error.diagnostic, None)
        }
        Some(id) if id < sources.len() => render(sources[id].1, &sources[id].2, error.diagnostic),
        Some(id) => {
            let files = &root.as_ref().unwrap().files[id - sources.len()];
            diagnostic_files(files, error.diagnostic, json)
        }
    }
}

fn execute(console: &mut Output) -> Result<u8, String> {
    distribution::check()?;
    let cli::Invocation { args, local_test } =
        match cli::arguments(console, env::args().skip(1).collect()) {
            Ok(Some(args)) => args,
            Ok(None) => return Ok(0),
            Err(message) => {
                let _ = io::Write::write_fmt(&mut io::stderr(), format_args!("{message}\n"));
                return Ok(2);
            }
        };
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    if a.first() == Some(&"fmt") {
        return match a.as_slice() {
            [_, path] => format::run(console, Path::new(path), false),
            [_, path, "--check"] => format::run(console, Path::new(path), true),
            _ => Err(format!(
                "gown {}: invalid arguments. Run 'gown help {}'.",
                a[0], a[0]
            )),
        };
    }
    let mut options = gownc::Options::default();
    let mut mappings = Vec::new();
    let mut filter = None;
    let mut diagnostics = None;
    let mut debug = false;
    let mut timeout = None;
    let mut test_flags = gownc::TestFlags::default();
    let mut package_root = None;
    let mut versions = BTreeMap::new();
    let (cmd, filename, output) = match a.as_slice() {
        [cmd @ ("check" | "emit-llvm" | "emit-header" | "doc" | "build" | "run" | "test"), f, flags @ ..] =>
        {
            let inspect = matches!(*cmd, "check" | "emit-llvm" | "emit-header" | "doc");
            let mut output = None;
            let mut iter = flags.iter();
            let mut profile = None;
            let mut tasks = None;
            while let Some(&flag) = iter.next() {
                match flag {
                    "--v" if *cmd == "test" => test_flags.verbose = true,
                    "--short" if *cmd == "test" => test_flags.short = true,
                    "--short=false" if *cmd == "test" => test_flags.short = false,
                    "--v=false" if *cmd == "test" => test_flags.verbose = false,
                    "--run" | "-run" if *cmd == "test" && filter.is_none() => {
                        filter = Some(*iter.next().ok_or("expected --run NAME")?);
                    }
                    "--timeout" | "-timeout" if *cmd == "test" && timeout.is_none() => {
                        timeout = Some(testing::duration(
                            iter.next().ok_or("expected --timeout 30s")?,
                        )?);
                    }
                    "--debug" if !debug && matches!(*cmd, "emit-llvm" | "build" | "run") => {
                        debug = true;
                    }
                    "--diagnostics" if diagnostics.is_none() => {
                        diagnostics = Some(match iter.next().copied() {
                            Some("json") => true,
                            Some("text") => false,
                            _ => return Err("expected --diagnostics text|json".into()),
                        });
                    }
                    "--tasks" => {
                        if tasks.is_some() {
                            return Err("expected only one --tasks".into());
                        }
                        tasks = Some(match iter.next().copied() {
                            Some("pool") => true,
                            Some("native") => false,
                            _ => return Err("expected --tasks pool|native".into()),
                        });
                    }
                    "--package-version" => {
                        let (path, version) = iter
                            .next()
                            .and_then(|s| s.split_once('='))
                            .ok_or("expected --package-version PATH=vX.Y.Z")?;
                        if !gownc::is_local_package_path(path) {
                            return Err(format!("invalid or reserved local package path '{path}'"));
                        }
                        if !exact_version(version) {
                            return Err(format!("invalid version for '{path}', expected vX.Y.Z"));
                        }
                        if let Some(prev) = versions.insert(path.to_owned(), version.to_owned()) {
                            return Err(format!(
                                "multiple versions for '{path}': {prev} and {version}"
                            ));
                        }
                    }
                    "--package-root" => {
                        if package_root.is_some() {
                            return Err("expected only one --package-root".into());
                        }
                        package_root = Some(PackageRoot::new(
                            iter.next().ok_or("expected --package-root DIR")?,
                        )?);
                    }
                    "--package" => {
                        let (path, file) = iter
                            .next()
                            .and_then(|s| s.split_once('='))
                            .filter(|(p, f)| !p.is_empty() && !f.is_empty())
                            .ok_or("expected --package PATH=FILE")?;
                        mappings.push((path, file));
                    }
                    "-o" if *cmd == "build" && output.is_none() => {
                        output = Some(iter.next().copied().ok_or("expected -o output")?);
                    }
                    _ if !inspect => {
                        return Err(format!(
                            "gown {}: invalid arguments. Run 'gown help {}'.",
                            a[0], a[0]
                        ))
                    }
                    "--lib" => options.library = true,
                    "--target" => {
                        options.target = match iter.next().copied() {
                            Some("host") => gownc::Target::Host,
                            Some("thumbv7em-none-eabi") => gownc::Target::CortexM4,
                            _ => {
                                return Err(format!(
                                    "gown {}: invalid arguments. Run 'gown help {}'.",
                                    a[0], a[0]
                                ))
                            }
                        }
                    }
                    "--allocator" => {
                        options.external_allocator = match iter.next().copied() {
                            Some("system") => false,
                            Some("external") => true,
                            _ => {
                                return Err(format!(
                                    "gown {}: invalid arguments. Run 'gown help {}'.",
                                    a[0], a[0]
                                ))
                            }
                        }
                    }
                    "--profile" => {
                        profile = Some(match iter.next().copied() {
                            Some("core") => gownc::Profile::Core,
                            Some("alloc") => gownc::Profile::Alloc,
                            Some("std") => gownc::Profile::Std,
                            _ => {
                                return Err(format!(
                                    "gown {}: invalid arguments. Run 'gown help {}'.",
                                    a[0], a[0]
                                ))
                            }
                        })
                    }
                    _ => {
                        return Err(format!(
                            "gown {}: invalid arguments. Run 'gown help {}'.",
                            a[0], a[0]
                        ))
                    }
                }
            }
            options.profile = profile.unwrap_or(match options.target {
                gownc::Target::Host => gownc::Profile::Std,
                gownc::Target::CortexM4 => gownc::Profile::Core,
            });
            options.pool_tasks = tasks.unwrap_or(!inspect);
            (*cmd, *f, output)
        }
        _ => {
            return Err(format!(
                "gown {}: invalid arguments. Run 'gown help {}'.",
                a[0], a[0]
            ))
        }
    };
    let json = diagnostics.unwrap_or(false);
    let path = Path::new(filename);
    if package_root.is_none() {
        package_root = PackageRoot::adjacent(path)?;
    }
    if !versions.is_empty() {
        let root = package_root
            .as_mut()
            .ok_or("--package-version requires --package-root DIR")?;
        for (name, version) in versions {
            root.pin(name, version)?;
        }
    }
    if let Some(root) = &package_root {
        for (name, file) in &mappings {
            if root.versions.contains_key(*name) {
                return Err(format!(
                    "E101: choose either --package or an exact version for '{name}'"
                ));
            }
            root.explicit(file)?;
        }
    }
    let entry = Sources::select(path, cmd == "test")?;
    let source = entry.texts();
    let mut sources = Vec::new();
    for (name, file) in mappings {
        sources.push((name, file, read_source(file)?));
    }
    let assets = source.iter().any(|s| s.contains("//go:embed"))
        || sources.iter().any(|(_, _, s)| s.contains("//go:embed"));
    let packages: Vec<_> = sources
        .iter()
        .map(|(path, _, source)| gownc::Package { path, source })
        .collect();
    if cmd == "test" {
        if packages.iter().any(|p| p.path == "testing") {
            return Err("testing is reserved by gown test".into());
        }
        let selected = entry
            .0
            .iter()
            .map(|(name, _)| !path.is_dir() || name.ends_with("_test.gown"))
            .collect::<Vec<_>>();
        let cases =
            gownc::test_cases(&source, &selected).map_err(|d| diagnostic_files(&entry, d, json))?;
        let package = testing::package_name(path, package_root.as_ref());
        let mut report = testing::Report::new(local_test, test_flags.verbose);
        for case in cases
            .iter()
            .filter(|test| filter.map_or(true, |n| test.name == n))
        {
            if let Some(root) = package_root.as_mut() {
                root.files.clear();
            }
            let mut provider = project::Loader {
                entry: path,
                explicit: &sources,
                root: package_root.as_mut(),
            };
            let loader = (assets || provider.root.is_some())
                .then_some(&mut provider as &mut dyn gownc::PackageLoader);
            let ir =
                gownc::emit_test_with_flags(&source, case, options, &packages, loader, test_flags)
                    .map_err(|e| diagnose(e, &entry, &sources, &mut package_root, json))?;
            report.run(
                console,
                &entry,
                case,
                &ir,
                timeout.unwrap_or(std::time::Duration::from_secs(30)),
            )?;
        }
        if report.is_empty() {
            let mut provider = project::Loader {
                entry: path,
                explicit: &sources,
                root: package_root.as_mut(),
            };
            let loader = (assets || provider.root.is_some())
                .then_some(&mut provider as &mut dyn gownc::PackageLoader);
            gownc::check_tests(&source, options, &packages, loader)
                .map_err(|e| diagnose(e, &entry, &sources, &mut package_root, json))?;
            if cases.is_empty() && !entry.0.iter().any(|(name, _)| name.ends_with("_test.gown")) {
                writeln!(console, "?   \t{package}\t[no test files]");
                return Ok(0);
            }
        }
        return Ok(report.finish(console, &package));
    }
    let mut provider = project::Loader {
        entry: path,
        explicit: &sources,
        root: package_root.as_mut(),
    };
    let loader = (assets || provider.root.is_some())
        .then_some(&mut provider as &mut dyn gownc::PackageLoader);
    if cmd == "doc" {
        let doc = gownc::doc_files(&source, options, &packages, loader)
            .map_err(|e| diagnose(e, &entry, &sources, &mut package_root, json))?;
        write!(console, "{doc}");
        return Ok(0);
    }
    if cmd == "emit-header" {
        let header = gownc::emit_header_files(&source, options, &packages, loader)
            .map_err(|e| diagnose(e, &entry, &sources, &mut package_root, json))?;
        write!(console, "{header}");
        return Ok(0);
    }
    let result = if debug {
        let named = entry
            .0
            .iter()
            .map(|(n, s)| (n.as_str(), s.as_str()))
            .collect::<Vec<_>>();
        gownc::emit_debug_files(&named, options, &packages, loader).map(Some)
    } else if cmd == "check" {
        gownc::check_files(&source, options, &packages, loader).map(|_| None)
    } else {
        gownc::emit_llvm_files(&source, options, &packages, loader).map(Some)
    };
    let ir = result.map_err(|e| diagnose(e, &entry, &sources, &mut package_root, json))?;
    let Some(ir) = ir else { return Ok(0) };

    if cmd == "emit-llvm" {
        write!(console, "{ir}");
        return Ok(0);
    }
    compile(path, &ir, cmd == "run", output)
}
fn main() -> ExitCode {
    let mut stdout = Output::new(io::stdout());
    match execute(&mut stdout).and_then(|code| stdout.finish(code)) {
        Ok(v) => ExitCode::from(v),
        Err(e) => {
            let _ = io::Write::write_fmt(&mut io::stderr(), format_args!("{e}\n"));
            ExitCode::FAILURE
        }
    }
}
