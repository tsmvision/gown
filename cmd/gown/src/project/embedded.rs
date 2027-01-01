// Copyright 2020 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/cmd/go/internal/load/pkg.go resolveEmbed.
// See src/slices/LICENSE and PATENTS.

use super::{fs, is_link, metadata, Path};
use gownc::embed::{valid_name, Pattern};

fn children(dir: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF-8 embedded file name")?;
        names.push(name);
    }
    names.sort();
    Ok(names)
}

// A directory selected explicitly or by a glob contributes its regular
// descendants. Only this walk skips dot and underscore prefixes by default.
fn collect_dir(root: &Path, dir: &str, all: bool, files: &mut Vec<String>) -> Result<(), String> {
    let start = files.len();
    let mut pending = vec![dir.to_owned()];
    while let Some(parent) = pending.pop() {
        for name in children(&root.join(&parent))? {
            let hidden = name.starts_with(['.', '_']);
            if hidden && (!all || !valid_name(&name)) {
                continue;
            }
            let relative = format!("{parent}/{name}");
            let path = root.join(&relative);
            let info = fs::symlink_metadata(&path).map_err(|e| format!("{relative}: {e}"))?;
            if is_link(&info) {
                continue;
            }
            let kind = info.file_type();
            if !valid_name(&name) {
                if kind.is_dir() {
                    continue;
                }
                return Err(format!("invalid embedded file name '{relative}'"));
            }
            if kind.is_dir() && metadata(&path.join("gown.mod"))?.is_none() {
                pending.push(relative);
            } else if kind.is_file() {
                files.push(relative);
            }
        }
    }
    if files.len() == start {
        return Err(format!("directory '{dir}' contains no embeddable files"));
    }
    Ok(())
}

pub(super) fn expand(root: &Path, pattern: &Pattern) -> Result<Vec<String>, String> {
    let mut dirs = vec![String::new()];
    let mut files = Vec::new();
    for (i, component) in pattern.components.iter().enumerate() {
        let last = i + 1 == pattern.components.len();
        for parent in std::mem::take(&mut dirs) {
            let names = match component.literal() {
                Some(name) => vec![name.to_owned()],
                None => children(&root.join(&parent))?,
            };
            for name in names {
                if !component.matches(&name) {
                    continue;
                }
                if !valid_name(&name) {
                    return Err(format!("invalid embedded name '{name}'"));
                }
                let relative = if parent.is_empty() {
                    name
                } else {
                    format!("{parent}/{name}")
                };
                let path = root.join(&relative);
                let Some(kind) = metadata(&path)? else { continue };
                if kind.is_dir() {
                    if metadata(&path.join("gown.mod"))?.is_some() {
                        return Err(format!("'{relative}' crosses a package module boundary"));
                    }
                    if last {
                        collect_dir(root, &relative, pattern.include_hidden, &mut files)?;
                    } else {
                        dirs.push(relative);
                    }
                } else if last && kind.is_file() {
                    files.push(relative);
                } else if last {
                    return Err(format!("expected a regular file at '{relative}'"));
                }
            }
        }
    }
    Ok(files)
}
