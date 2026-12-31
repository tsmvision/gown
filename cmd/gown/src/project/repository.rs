// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted from go1.0.1 src/cmd/go/get.go, tag_test.go and vcs.go
// (Copyright 2012 The Go Authors). See upstream/go1.0.1/LICENSE and PATENTS.
use super::{fs, metadata, Path};

// The tagged selectTag deliberately ignores the installed version.
// There is only one supported repository label at this release.
fn select_tag<'a>(tags: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    tags.into_iter().find(|tag| *tag == "go1")
}

fn repository_host(import: &str) -> Result<(), &'static str> {
    let (host, _) = import
        .split_once('/')
        .ok_or("import path doesn't contain a slash")?;
    if !host.contains('.') {
        return Err("import path doesn't contain a hostname");
    }
    Ok(())
}

// A local package root may contain materialized repository snapshots. Pins,
// manifest-local imports and explicit mappings take precedence at the caller.
pub(super) fn snapshot(dir: &Path, part: &str, import: &str) -> Result<String, String> {
    let host = repository_host(import);
    if host.is_err()
        && (metadata(&dir.join(format!("{part}.gown")))?.is_some()
            || metadata(&dir.join(part))?.is_some())
    {
        return Ok(part.to_owned());
    }
    // Avoid enumerating large package directories on the ordinary path.
    let tagged = format!("{part}@go1");
    if metadata(&dir.join(&tagged))?.is_none()
        && metadata(&dir.join(format!("{tagged}.gown")))?.is_none()
    {
        return Ok(part.to_owned());
    }
    // On case-insensitive file systems a path lookup can match GO1. Inspect
    // the actual entry names before selecting a case-sensitive Go tag.
    let prefix = format!("{part}@");
    let error = |e: std::io::Error| format!("{}: {e}", dir.display());
    for entry in fs::read_dir(dir).map_err(error)? {
        let file = entry.map_err(error)?.file_name();
        let Some(suffix) = file.to_str().and_then(|name| name.strip_prefix(&prefix)) else {
            continue;
        };
        let label = suffix.strip_suffix(".gown").unwrap_or(suffix);
        if select_tag([label]).is_some() {
            host.map_err(|why| format!("{why}: '{import}'"))?;
            return Ok(tagged);
        }
    }
    Ok(part.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_only_go1_regardless_of_version_or_order() {
        // All 35 tags from TestSelectTag. Only {"anything", "go1"} is active.
        let candidates = [
            "go.r58",
            "go.r58.1",
            "go.r59",
            "go.r59.1",
            "go.r61",
            "go.r61.1",
            "go.weekly.2010-01-02",
            "go.weekly.2011-10-12",
            "go.weekly.2011-10-12.1",
            "go.weekly.2011-10-14",
            "go.weekly.2011-11-01",
            "go1",
            "go1.0.1",
            "go1.999",
            "go1.9.2",
            "go5",
            "release.r59",
            "release.r59.1",
            "release",
            "weekly.2011-10-12",
            "weekly.2011-10-12.1",
            "weekly",
            "foo",
            "bar",
            "go.f00",
            "go!r60",
            "go.1999-01-01",
            "go.2x",
            "go.20000000000000",
            "go.2.",
            "go.2.0",
            "go2x",
            "go20000000000000",
            "go2.",
            "go2.0",
        ];
        assert_eq!(select_tag(candidates), Some("go1"));
        assert_eq!(select_tag(candidates.into_iter().rev()), Some("go1"));
        assert_eq!(
            select_tag(candidates.into_iter().filter(|t| *t != "go1")),
            None
        );
        assert_eq!(select_tag(["GO1", "go1.0.1", "go1 ", "v1.0.0"]), None);
        assert_eq!(select_tag([]), None);
    }
}
