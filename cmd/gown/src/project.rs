// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Directory selection adapts Go 1.27.5 src/go/parser/interface.go ParseDir
// and src/go/build/build.go matchFile (Copyright 2011 The Go Authors).
// Manifest directives adapt src/cmd/vendor/golang.org/x/mod/modfile/rule.go
// (Copyright 2018 The Go Authors). See compiler/gownc/src/llvm/scheduler
// for the identical LICENSE and PATENTS.
use super::*;
mod embedded;
mod repository;

pub(super) struct Sources(pub(super) Vec<(String, String)>);

fn is_link(info: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Include directory junctions and other reparse points.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    info.file_type().is_symlink()
}

fn metadata(path: &Path) -> Result<Option<fs::FileType>, String> {
    match fs::symlink_metadata(path) {
        Ok(info) if is_link(&info) => Err(format!(
            "{}: symbolic links are not allowed",
            path.display()
        )),
        Ok(info) => Ok(Some(info.file_type())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn file_name(file: &Path) -> Result<&str, String> {
    file.to_str()
        .ok_or_else(|| "non-UTF-8 package file name".into())
}

impl Sources {
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        Self::select(path, false)
    }

    pub(super) fn select(path: &Path, tests: bool) -> Result<Self, String> {
        let mut files = Vec::new();
        if path.is_dir() {
            if !matches!(metadata(path)?,Some(t) if t.is_dir()) {
                return Err(format!("{}: expected a package directory", path.display()));
            }
            let entries = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            for entry in entries {
                let entry = entry.map_err(|e| e.to_string())?;
                let name = entry.file_name();
                let Some(n)=name.to_str() else{continue};
                if !n.ends_with(".gown")
                    || n.starts_with(['.', '_'])
                    || (!tests && n.ends_with("_test.gown"))
                    || n.contains('@')
                {
                    continue;
                }
                let p = entry.path();
                if matches!(metadata(&p)?,Some(t) if t.is_dir()) {
                    continue;
                }
                files.push(p);
            }
            files.sort();
            if files.is_empty() {
                return Err(format!("{}: E101: no package source files", path.display()));
            }
        } else {
            files.push(path.to_owned());
        }
        let mut sources = Vec::with_capacity(files.len());
        for p in files {
            if !matches!(metadata(&p)?,Some(t) if t.is_file()) {
                return Err(format!(
                    "{}: expected a regular package source",
                    p.display()
                ));
            }
            let name = file_name(&p)?;
            sources.push((name.to_owned(), read_source(name)?));
        }
        Ok(Self(sources))
    }

    pub(super) fn texts(&self) -> Vec<&str> {
        self.0.iter().map(|(_, text)| text.as_str()).collect()
    }

    pub(super) fn location(&self, mut pos: gownc::Span) -> (&str, &str, gownc::Span) {
        for (name, text) in &self.0 {
            let lines = gownc::source_lines(text);
            if pos.line <= lines {
                return (name, text, pos);
            }
            pos.line -= lines;
        }
        let (name, text) = &self.0[0];
        (name, text, pos)
    }
}

struct Manifest {
    module: String,
    pins: BTreeMap<String, String>,
}

impl Manifest {
    fn read(root: &Path) -> Result<Option<Self>, String> {
        let file = root.join("gown.mod");
        match metadata(&file)? {
            None => return Ok(None),
            Some(t) if t.is_file() => (),
            _ => return Err(format!("{}: expected a regular manifest", file.display())),
        }
        let text = read_source(file_name(&file)?)?;
        let mut module = None;
        let mut pins = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            let error = |why: &str| format!("{}:{}:1: E101: {why}", file.display(), i + 1);
            let mut words = line.split_whitespace().take_while(|w| !w.starts_with("//"));
            match (words.next(), words.next(), words.next(), words.next()) {
                (None, ..) => (),
                (Some("module"), Some(name), None, None) => {
                    if !gownc::is_local_package_path(name) {
                        return Err(error("invalid or reserved module path"));
                    }
                    if module.replace(name.to_owned()).is_some() {
                        return Err(error("duplicate module directive"));
                    }
                }
                (Some("require"), Some(path), Some(version), None) => {
                    if !gownc::is_local_package_path(path) {
                        return Err(error("invalid or reserved dependency path"));
                    }
                    if !exact_version(version) {
                        return Err(error("expected an exact dependency version vX.Y.Z"));
                    }
                    if let Some(prev) = pins.insert(path.to_owned(), version.to_owned()) {
                        return Err(error(&format!(
                            "multiple versions for '{path}': {prev} and {version}"
                        )));
                    }
                }
                _ => return Err(error("expected module PATH or require PATH vX.Y.Z")),
            }
        }
        let module = module
            .ok_or_else(|| format!("{}:1:1: E101: missing module directive", file.display()))?;
        if pins
            .keys()
            .any(|p| p == &module || p.starts_with(&format!("{module}/")))
        {
            return Err(format!(
                "{}: E101: a local package cannot be pinned",
                file.display()
            ));
        }
        Ok(Some(Self { module, pins }))
    }
}

pub(super) struct PackageRoot {
    dir: PathBuf,
    module: Option<String>,
    pub(super) files: Vec<Sources>,
    pub(super) versions: BTreeMap<String, String>,
    pub(super) source_error: Option<String>,
}

impl PackageRoot {
    pub(super) fn module(&self) -> Option<&str> {
        self.module.as_deref()
    }

    pub(super) fn new(dir: &str) -> Result<Self, String> {
        let dir = PathBuf::from(dir);
        if !matches!(metadata(&dir)?,Some(t) if t.is_dir()) {
            return Err(format!("{}: expected a package directory", dir.display()));
        }
        let manifest = Manifest::read(&dir)?;
        let (module, versions) =
            manifest.map_or_else(|| (None, BTreeMap::new()), |m| (Some(m.module), m.pins));
        Ok(Self {
            dir,
            module,
            versions,
            files: Vec::new(),
            source_error: None,
        })
    }

    pub(super) fn adjacent(entry: &Path) -> Result<Option<Self>, String> {
        let dir = if entry.is_dir() {
            entry
        } else {
            entry
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
        };
        if metadata(&dir.join("gown.mod"))?.is_some() {
            Self::new(file_name(dir)?).map(Some)
        } else {
            Ok(None)
        }
    }

    pub(super) fn pin(&mut self, name: String, version: String) -> Result<(), String> {
        if self.local(&name).is_some() || self.module.as_deref() == Some(&name) {
            return Err(format!("E101: cannot pin local package '{name}'"));
        }
        if let Some(prev) = self.versions.get(&name) {
            if *prev != version {
                return Err(format!(
                    "E101: multiple versions for '{name}': {prev} and {version}"
                ));
            }
        }
        self.versions.insert(name, version);
        Ok(())
    }

    fn local<'a>(&self, name: &'a str) -> Option<&'a str> {
        name.strip_prefix(self.module.as_deref()?)?
            .strip_prefix('/')
    }

    pub(super) fn explicit(&self, file: &str) -> Result<(), String> {
        if self.module.is_none() {
            return Ok(());
        }
        let root = self.dir.canonicalize().map_err(|e| e.to_string())?;
        let real = Path::new(file)
            .canonicalize()
            .map_err(|e| format!("{file}: {e}"))?;
        if !real.starts_with(root) {
            return Err(format!(
                "E101: explicit mapping '{file}' escapes the declared module root"
            ));
        }
        Ok(())
    }

    fn file(&self, name: &str) -> Result<PathBuf, String> {
        let pin = self.versions.get(name);
        let rel = match self.local(name) {
            Some(suffix) => suffix,
            None if self.module.is_some() && pin.is_none() => {
                return Err(format!(
                    "missing exact requirement for '{name}' in gown.mod"
                ))
            }
            None => name,
        };
        let mut dir = self.dir.clone();
        let mut parts = rel.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                let last = match pin {
                    Some(version) => format!("{part}@{version}"),
                    None if self.module.is_some() => part.to_owned(),
                    None => repository::snapshot(&dir, part, name)?,
                };
                let single = dir.join(format!("{last}.gown"));
                let multi = dir.join(last);
                let a = metadata(&single)?;
                let b = metadata(&multi)?;
                if matches!(a,Some(t) if !t.is_file()) {
                    return Err(format!(
                        "{}: expected a regular package source",
                        single.display()
                    ));
                }
                if matches!(b,Some(t) if t.is_dir()) {
                    if a.is_some() {
                        return Err(format!(
                            "ambiguous package '{name}' has a file and a directory"
                        ));
                    }
                    if let Some(dep) = Manifest::read(&multi)? {
                        if dep.module != name {
                            return Err(format!(
                                "module '{}' does not match import '{name}'",
                                dep.module
                            ));
                        }
                        for (path, version) in dep.pins {
                            if self.versions.get(&path) != Some(&version) {
                                return Err(format!("conflicting requirement in {name}: {path} {version} must match the root pin"));
                            }
                        }
                    }
                    return Ok(multi);
                }
                if a.is_none() {
                    return Err(format!(
                        "{}: missing package source for '{name}'",
                        single.display()
                    ));
                }
                return Ok(single);
            }
            dir.push(part);
            if !matches!(metadata(&dir)?,Some(t) if t.is_dir()) {
                return Err(format!(
                    "{}: expected a package directory for '{name}'",
                    dir.display()
                ));
            }
        }
        Err("invalid local import".into())
    }

    fn discover(&mut self, name: &str) -> Result<&Sources, String> {
        let path = self.file(name)?;
        let sources = Sources::read(&path).map_err(|message| {
            self.source_error = Some(message);
            "could not read package source".to_owned()
        })?;
        self.files.push(sources);
        Ok(self.files.last().unwrap())
    }
}

impl gownc::PackageLoader for PackageRoot {
    fn load(&mut self, name: &str) -> Result<&str, String> {
        let sources = self.discover(name)?;
        if sources.0.len() != 1 {
            return Err("expected a single-file import".into());
        }
        Ok(&sources.0[0].1)
    }

    fn load_files(&mut self, name: &str) -> Result<Vec<&str>, String> {
        Ok(self.discover(name)?.texts())
    }
}

// Assets are resolved relative to the file's own package. No search along
// the import path, symlink traversal or descent into another module.
pub(super) struct Loader<'a> {
    pub entry: &'a Path,
    pub explicit: &'a [(&'a str, &'a str, String)],
    pub root: Option<&'a mut PackageRoot>,
}

impl Loader<'_> {
    fn asset_dir(&self, package: Option<&str>) -> Result<PathBuf, String> {
        let mut base = match package {
            None => self.entry.to_owned(),
            Some(path) => match self.explicit.iter().find(|(p, _, _)| *p == path) {
                Some((_, file, _)) => PathBuf::from(file),
                None => self
                    .root
                    .as_deref()
                    .ok_or("missing package root")?
                    .file(path)?,
            },
        };
        if !base.is_dir() {
            base.pop();
        }
        if base.as_os_str().is_empty() {
            base.push(".");
        }
        Ok(base)
    }
}

impl gownc::PackageLoader for Loader<'_> {
    fn load(&mut self, name: &str) -> Result<&str, String> {
        self.root
            .as_deref_mut()
            .ok_or("missing package root")?
            .load(name)
    }

    fn load_files(&mut self, name: &str) -> Result<Vec<&str>, String> {
        self.root
            .as_deref_mut()
            .ok_or("missing package root")?
            .load_files(name)
    }

    fn match_assets(
        &mut self,
        package: Option<&str>,
        pattern: &gownc::embed::Pattern,
    ) -> Result<Vec<String>, String> {
        embedded::expand(&self.asset_dir(package)?, pattern)
    }

    fn load_asset(&mut self, package: Option<&str>, name: &str) -> Result<Vec<u8>, String> {
        let mut base = self.asset_dir(package)?;
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            if !matches!(
                Path::new(part).components().next(),
                Some(std::path::Component::Normal(_))
            ) || Path::new(part).components().count() != 1
            {
                return Err("expected a package-relative path".into());
            }
            base.push(part);
            let kind = metadata(&base)?.ok_or("file does not exist")?;
            if parts.peek().is_none() {
                if !kind.is_file() {
                    return Err("expected a regular file".into());
                }
                return fs::read(base).map_err(|e| e.to_string());
            }
            if !kind.is_dir() || metadata(&base.join("gown.mod"))?.is_some() {
                return Err("cannot cross a package module boundary".into());
            }
        }
        Err("empty embedded path".into())
    }
}
