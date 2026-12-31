// Copyright 2009, 2017 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from findGOROOT and the compiler version check in Go 1.27.5.
// See docs/go-reuse.md and library/slices/LICENSE.

use std::{env, fs, path::Path};

// The upstream release ID is independent of Cargo's package version.
pub const VERSION: &str = include_str!("../../../VERSION");

pub fn check() -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| format!("cannot locate gown executable: {e}"))?;
    let Some(bin) = exe.parent() else {return Ok(())};
    let Some(root) = bin.parent() else {return Ok(())};
    if bin.file_name().and_then(|s| s.to_str()) != Some("bin") {
        return Ok(());
    }
    // Avoid interpreting a general-purpose bin directory as a distribution.
    let stamp = root.join("library/gown.version");
    if root
        .file_name()
        .map_or(false, |n| n.to_string_lossy().starts_with("gown-"))
        || stamp
            .try_exists()
            .map_err(|e| format!("{}: {e}", stamp.display()))?
    {
        let value = fs::read_to_string(&stamp).map_err(|e| {
            format!(
                "{}: {e}. Extract the complete gown {VERSION} archive into a fresh directory",
                stamp.display()
            )
        })?;
        validate(&stamp, &value)?;
    }
    Ok(())
}

fn validate(stamp: &Path, installed: &str) -> Result<(), String> {
    let id = installed
        .strip_suffix("\r\n")
        .or_else(|| installed.strip_suffix('\n'))
        .unwrap_or(installed);
    if id == VERSION {
        Ok(())
    } else {
        Err(format!("incompatible package set {id:?} in {} for gown {VERSION}. Extract the complete matching archive into a fresh directory", stamp.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_release_id_is_exact_except_for_one_line_ending() {
        let path = Path::new("library/gown.version");
        assert!(VERSION.starts_with("go"));
        validate(path, VERSION).unwrap();
        validate(path, &format!("{VERSION}\n")).unwrap();
        validate(path, &format!("{VERSION}\r\n")).unwrap();
        for other in [
            "",
            "0",
            env!("CARGO_PKG_VERSION"),
            &VERSION[2..],
            &format!("v{}", &VERSION[2..]),
            &format!("{VERSION} "),
            &format!("{VERSION}\n\n"),
            &format!("{VERSION}.2"),
            &format!("{VERSION}\n0.8.1"),
        ] {
            let error = validate(path, other).unwrap_err();
            assert!(error.contains(VERSION) && error.contains("matching archive"));
        }
    }
}
