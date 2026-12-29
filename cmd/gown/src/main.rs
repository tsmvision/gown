#![forbid(unsafe_code)]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const USAGE: &str = "Gown 0.1.0 (bootstrap)
  gown check FILE
  gown emit-llvm FILE
  gown build FILE [-o OUTPUT]
  gown run FILE
  gown --version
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
fn execute() -> Result<u8, String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    let (cmd, filename, output) = match a.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            return Ok(0);
        }
        ["--version" | "-V"] => {
            println!("gown {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        [cmd @ ("check" | "run" | "emit-llvm" | "build"), f] => (*cmd, *f, None),
        ["build", f, "-o", out] => ("build", *f, Some(*out)),
        _ => return Err(USAGE.into()),
    };
    let path = Path::new(filename);
    let source = fs::read_to_string(path).map_err(|e| format!("{filename}: {e}"))?;
    let report = |d: gownc::Diagnostic| format!("{filename}:{d}");
    if cmd == "check" {
        gownc::check(&source).map_err(report)?;
        return Ok(0);
    }
    let ir = gownc::emit_llvm(&source).map_err(report)?;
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
