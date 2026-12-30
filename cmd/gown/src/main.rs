#![forbid(unsafe_code)]
use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const USAGE: &str = concat!("Gown ", env!("CARGO_PKG_VERSION"), " (bootstrap)
  gown check FILE [OPTIONS]
  gown emit-llvm FILE [OPTIONS]
  gown build FILE [-o OUTPUT] [--tasks pool|native] [--package-root DIR] [--package-version PATH=vX.Y.Z]... [--package PATH=FILE]...
  gown run FILE [--tasks pool|native] [--package-root DIR] [--package-version PATH=vX.Y.Z]... [--package PATH=FILE]...
  gown --version
OPTIONS: --lib  --profile core|alloc|std  --target host|thumbv7em-none-eabi
  --tasks pool|native  --allocator system|external  --package PATH=FILE (repeatable)  --package-root DIR
  --package-version PATH=vX.Y.Z (repeatable, needs --package-root)
Set GOWN_CLANG to the path of an LLVM Clang executable.");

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

fn compile(file: &Path, ir: &str, run: bool, output: Option<&str>) -> Result<u8, String> {
    let temp = Scratch::new().map_err(|e| e.to_string())?;
    let input = temp.0.join("program.ll");
    let exe = temp.0.join(format!("program{}", env::consts::EXE_SUFFIX));
    fs::write(&input, ir).map_err(|e| e.to_string())?;
    let clang = env::var_os("GOWN_CLANG").unwrap_or_else(|| "clang".into());
    let mut linker = Command::new(clang);
    linker
        .args(["-O2", "-Wno-override-module", "-x", "ir"])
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
    // The IR calls printf by name, bypassing the inline MSVC stdio headers.
    #[cfg(all(windows, target_env = "msvc"))]
    linker.args(["-Xlinker", "legacy_stdio_definitions.lib"]);
    let status = linker
        .status()
        .map_err(|e| format!("failed to start Clang: {e}"))?;
    if !status.success() {
        return Err(format!("Clang failed ({status})"));
    }
    if run {
        let status = Command::new(exe).status().map_err(|e| e.to_string())?;
        return Ok(status.code().unwrap_or(1) as u8);
    }
    let out = match output {
        Some(path) => PathBuf::from(path),
        None => {
            let mut name = file.file_stem().ok_or("invalid file name")?.to_owned();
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
    println!("{}", out.display());
    Ok(0)
}
fn render(filename: &str, source: &str, error: gownc::Diagnostic) -> String {
    use std::fmt::Write;
    let mut out = format!("{filename}:{error}");
    let excerpt = |out: &mut String, at: gownc::Span| {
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
    excerpt(&mut out, error.span);
    for (at, note) in error.related {
        write!(out, "\nnote: {filename}:{}:{}: {note}", at.line, at.column).unwrap();
        excerpt(&mut out, at);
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

// The compiler requests only validated import names, once per dependency.
// Keep each file's spelling and contents for diagnostics after the graph walk.
struct PackageRoot {
    dir: PathBuf,
    files: Vec<(String, String)>,
    versions: BTreeMap<String, String>,
    source_error: Option<String>,
}

impl PackageRoot {
    fn new(dir: &str) -> Result<Self, String> {
        let dir = PathBuf::from(dir);
        if !dir.is_dir() {
            return Err(format!("{}: expected a package directory", dir.display()));
        }
        Ok(Self {
            dir,
            files: Vec::new(),
            versions: BTreeMap::new(),
            source_error: None,
        })
    }

    fn file(&self, name: &str) -> Result<PathBuf, String> {
        let mut file = self.dir.clone();
        // Check every component before descending. Never follow a discovered
        // symlink or open a device, directory or pipe as a source file.
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            let last = parts.peek().is_none();
            if last {
                if let Some(pin) = self.versions.get(name) {
                    file.push(format!("{part}@{pin}.gown"));
                } else {
                    file.push(format!("{part}.gown"));
                }
            } else {
                file.push(part);
            }
            let ty = fs::symlink_metadata(&file)
                .map_err(|e| format!("{}: {e}", file.display()))?
                .file_type();
            if ty.is_symlink() {
                return Err(format!(
                    "{}: symbolic links are not allowed",
                    file.display()
                ));
            }
            if (last && !ty.is_file()) || (!last && !ty.is_dir()) {
                return Err(format!(
                    "{}: expected a regular package source and directories",
                    file.display()
                ));
            }
        }
        Ok(file)
    }
}

impl gownc::PackageLoader for PackageRoot {
    fn load(&mut self, name: &str) -> Result<&str, String> {
        let file = self.file(name)?;
        let filename = file
            .to_str()
            .ok_or("non-UTF-8 package file name")?
            .to_owned();
        let source = read_source(&filename).map_err(|message| {
            // Preserve the source's own UTF-8 location and repair hint.
            self.source_error = Some(message);
            "could not read package source".to_owned()
        })?;
        self.files.push((filename, source));
        Ok(&self.files.last().unwrap().1)
    }
}

fn execute() -> Result<u8, String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    let mut options = gownc::Options::default();
    let mut mappings = Vec::new();
    let mut package_root = None;
    let mut versions = BTreeMap::new();
    let (cmd, filename, output) = match a.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            return Ok(0);
        }
        ["--version" | "-V"] => {
            println!("gown {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        [cmd @ ("check" | "emit-llvm" | "build" | "run"), f, flags @ ..] => {
            let inspect = matches!(*cmd, "check" | "emit-llvm");
            let mut output = None;
            let mut iter = flags.iter();
            let mut profile = None;
            let mut tasks = None;
            while let Some(&flag) = iter.next() {
                match flag {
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
                        output = Some(iter.next().copied().ok_or(USAGE)?);
                    }
                    _ if !inspect => return Err(USAGE.into()),
                    "--lib" => options.library = true,
                    "--target" => {
                        options.target = match iter.next().copied() {
                            Some("host") => gownc::Target::Host,
                            Some("thumbv7em-none-eabi") => gownc::Target::CortexM4,
                            _ => return Err(USAGE.into()),
                        }
                    }
                    "--allocator" => {
                        options.external_allocator = match iter.next().copied() {
                            Some("system") => false,
                            Some("external") => true,
                            _ => return Err(USAGE.into()),
                        }
                    }
                    "--profile" => {
                        profile = Some(match iter.next().copied() {
                            Some("core") => gownc::Profile::Core,
                            Some("alloc") => gownc::Profile::Alloc,
                            Some("std") => gownc::Profile::Std,
                            _ => return Err(USAGE.into()),
                        })
                    }
                    _ => return Err(USAGE.into()),
                }
            }
            options.profile = profile.unwrap_or(match options.target {
                gownc::Target::Host => gownc::Profile::Std,
                gownc::Target::CortexM4 => gownc::Profile::Core,
            });
            options.pool_tasks = tasks.unwrap_or(!inspect);
            (*cmd, *f, output)
        }
        _ => return Err(USAGE.into()),
    };
    if !versions.is_empty() {
        let root = package_root
            .as_mut()
            .ok_or("--package-version requires --package-root DIR")?;
        for (name, _) in &mappings {
            if versions.contains_key(*name) {
                return Err(format!(
                    "choose either --package or --package-version for '{name}'"
                ));
            }
        }
        root.versions = versions;
    }
    let path = Path::new(filename);
    let source = read_source(filename)?;
    let mut sources = Vec::new();
    for (name, file) in mappings {
        sources.push((name, file, read_source(file)?));
    }
    let packages: Vec<_> = sources
        .iter()
        .map(|(path, _, source)| gownc::Package { path, source })
        .collect();
    let loader = package_root
        .as_mut()
        .map(|root| root as &mut dyn gownc::PackageLoader);
    let result = if cmd == "check" {
        gownc::check_with_loader(&source, options, &packages, loader).map(|_| None)
    } else {
        gownc::emit_llvm_with_loader(&source, options, &packages, loader).map(Some)
    };
    let ir = result.map_err(|error| {
        if let Some(message) = package_root
            .as_mut()
            .and_then(|root| root.source_error.take())
        {
            return message;
        }
        match error.package {
            None => render(filename, &source, error.diagnostic),
            Some(id) if id < sources.len() => {
                render(sources[id].1, &sources[id].2, error.diagnostic)
            }
            Some(id) => {
                let (file, text) = &package_root.as_ref().unwrap().files[id - sources.len()];
                render(file, text, error.diagnostic)
            }
        }
    })?;
    let Some(ir) = ir else { return Ok(0) };

    if cmd == "emit-llvm" {
        print!("{ir}");
        return Ok(0);
    }
    compile(path, &ir, cmd == "run", output)
}
fn main() -> ExitCode {
    match execute() {
        Ok(v) => ExitCode::from(v),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
