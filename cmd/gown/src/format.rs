//! Validate the complete file set before replacing any source.
use super::*;
use std::io::Write;

fn replace(path: &Path, original: &str, formatted: &str) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "expected a writable regular source",
        ));
    }
    let tmp = path.with_file_name(format!(".gownfmt-{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let save = || {
        f.write_all(formatted.as_bytes())?;
        f.set_permissions(meta.permissions())?;
        drop(f);
        if fs::read_to_string(path)? != original {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "source changed during formatting",
            ));
        }
        fs::rename(&tmp, path)
    };
    let result = save();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub(super) fn run(console: &mut Output, path: &Path, check: bool) -> Result<u8, String> {
    let files = Sources::select(path, true)?;
    let formatted = gownc::format_files(&files.texts()).map_err(|e| render_files(&files, e))?;
    let mut status = 0;
    for ((name, text), new) in files.0.iter().zip(formatted) {
        if *text == new {
            continue;
        }
        if check {
            status = 1
        } else {
            replace(Path::new(name), text, &new).map_err(|e| format!("{name}: {e}"))?;
        }
        writeln!(console, "{name}");
    }
    Ok(status)
}
