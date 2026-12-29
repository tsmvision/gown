#![forbid(unsafe_code)]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const USAGE: &str = "Gown 0.1.0 (bootstrap)
  gown check FILE [OPTIONS]
  gown emit-llvm FILE [OPTIONS]
  gown build FILE [-o OUTPUT] [--package PATH=FILE]...
  gown run FILE [--package PATH=FILE]...
  gown --version
OPTIONS: --lib  --profile core|alloc|std  --target host|thumbv7em-none-eabi
  --allocator system|external  --package PATH=FILE (repeatable)
Set GOWN_CLANG to the path of an LLVM Clang executable.";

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
    let exe = temp.0.join("program");
    fs::write(&input, ir).map_err(|e| e.to_string())?;
    let clang = env::var_os("GOWN_CLANG").unwrap_or_else(|| "clang".into());
    let status = Command::new(clang)
        .args(["-O2", "-Wno-override-module", "-x", "ir"])
        .arg(&input)
        .arg("-o")
        .arg(&exe)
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
        None => PathBuf::from("build").join(file.file_stem().ok_or("invalid file name")?),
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

fn execute() -> Result<u8, String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    let mut options = gownc::Options::default();
    let mut mappings = Vec::new();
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
            while let Some(&flag) = iter.next() {
                match flag {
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
            (*cmd, *f, output)
        }
        _ => return Err(USAGE.into()),
    };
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
    let report = |error: gownc::PackageDiagnostic| match error.package {
        Some(id) => render(sources[id].1, &sources[id].2, error.diagnostic),
        None => render(filename, &source, error.diagnostic),
    };
    if cmd == "check" {
        gownc::check_with_packages(&source, options, &packages).map_err(report)?;
        return Ok(0);
    }
    let ir = gownc::emit_llvm_with_packages(&source, options, &packages).map_err(report)?;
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
