// Copyright 2009, 2017 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from findGOROOT and the compiler version check in Go 1.27.5.
// See docs/go-reuse.md and library/slices/LICENSE.

use std::{env, fs, path::Path};

const VERSION: &str = env!("CARGO_PKG_VERSION");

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
    if installed.trim_end() == VERSION {
        Ok(())
    } else {
        Err(format!("incompatible package set {:?} in {} for gown {VERSION}. Extract the complete matching archive into a fresh directory",installed.trim_end(),stamp.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_version_must_match_including_prerelease() {
        let path = Path::new("library/gown.version");
        validate(path, &format!("{VERSION}\r\n")).unwrap();
        for other in [
            "",
            "0",
            &format!("{VERSION}.2"),
            &format!("{VERSION}\n0.8.1"),
        ] {
            let error = validate(path, other).unwrap_err();
            assert!(error.contains(VERSION) && error.contains("matching archive"));
        }
    }
}
