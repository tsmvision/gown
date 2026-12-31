//! Compare compiler entry points without executing any generated program.
#![forbid(unsafe_code)]

use gownc::{Options, Package, PackageDiagnostic, Span};
use std::io::{self, Read};
use std::process::ExitCode;

fn located(source: &str, at: Span) -> bool {
    if at.line == 0 || at.column == 0 {
        return false;
    }
    source
        .split('\n')
        .nth(at.line - 1)
        .map_or(false, |line| line.is_char_boundary(at.column - 1))
}

// The fuzz driver never performs file lookup. A load must refer to one of
// the supplied files and each package may be requested only once per pass.
struct Loader<'a> {
    files: &'a [Package<'a>],
    order: Vec<usize>,
    missing: Option<String>,
}

impl gownc::PackageLoader for Loader<'_> {
    fn load(&mut self, path: &str) -> Result<&str, String> {
        let Some(id) = self.files.iter().position(|p| p.path == path) else {
            self.missing = Some(path.to_owned());
            return Err("missing test package".into());
        };
        assert!(
            !self.order.contains(&id),
            "repeated source request for {path}"
        );
        self.order.push(id);
        Ok(self.files[id].source)
    }
}

fn compare_discovery(
    entry: &str,
    packages: &[Package<'_>],
    explicit: &Result<String, PackageDiagnostic>,
) {
    let options = Options::default();
    let loader = || Loader {
        files: packages,
        order: Vec::new(),
        missing: None,
    };
    let mut first = loader();
    let mut second = loader();
    let checked = gownc::check_with_loader(entry, options, &[], Some(&mut first));
    let emitted = gownc::emit_llvm_with_loader(entry, options, &[], Some(&mut second));
    assert_eq!(first.order, second.order);
    assert_eq!(first.missing, second.missing);
    assert_eq!(checked.as_ref().err(), emitted.as_ref().err());
    assert_eq!(
        explicit.is_ok(),
        emitted.is_ok(),
        "lookup changed acceptance"
    );
    if let Err(e) = &emitted {
        let source = e
            .package
            .map_or(entry, |id| packages[first.order[id]].source);
        verify_location(source, e);
        if first.missing.is_some() || e.diagnostic.message == "invalid local import path" {
            // Eager lookup can locate a missing dependency before typing
            // reaches an earlier unknown name in the same file.
            assert_eq!(e.diagnostic.code, "E101");
            return;
        }
    }
    // Symbol suffixes and diagnostic indices reflect source order. Reorder
    // explicit mappings when the import graph visits them in another order.
    if first.order.iter().copied().eq(0..first.order.len()) {
        assert_eq!(&emitted, explicit);
    } else {
        let ordered: Vec<_> = first.order.iter().map(|&id| packages[id]).collect();
        assert_eq!(
            emitted,
            gownc::emit_llvm_with_packages(entry, options, &ordered)
        );
    }
}

fn verify_location(source: &str, error: &PackageDiagnostic) {
    let d = &error.diagnostic;
    assert!(!d.message.is_empty());
    assert!(located(source, d.span), "{error:?}");
    for (at, _) in &d.related {
        assert!(located(source, *at), "{error:?}");
    }
}

fn main() -> ExitCode {
    // Each argument gives an import name and its source length in bytes.
    // The remaining input is the entry file. No delimiter can collide with
    // an embedded zero, CRLF or a multibyte mutation.
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut entry = input.as_str();
    let specs: Vec<_> = std::env::args().skip(1).collect();
    let mut packages = Vec::new();
    for spec in &specs {
        let (path, len) = spec.rsplit_once('=').unwrap();
        let (source, rest) = entry.split_at(len.parse().unwrap());
        packages.push(Package { path, source });
        entry = rest;
    }
    let options = Options::default();
    let results = if packages.is_empty() {
        (
            gownc::check(entry).map_err(PackageDiagnostic::from),
            gownc::emit_llvm(entry).map_err(PackageDiagnostic::from),
        )
    } else {
        (
            gownc::check_with_packages(entry, options, &packages),
            gownc::emit_llvm_with_packages(entry, options, &packages),
        )
    };
    // All outputs share one acceptance contract. A rejected input must
    // carry the same code, locations, related messages and repair.
    let header = gownc::emit_header_files(&[entry], options, &packages, None);
    let debug = gownc::emit_debug_files(&[("fuzz.gown", entry)], options, &packages, None);
    assert_eq!(results.0.as_ref().err(), header.as_ref().err());
    assert_eq!(results.0.as_ref().err(), debug.as_ref().err());
    if entry.trim_start().starts_with("package main") && results.0.is_ok() {
        let doc = gownc::doc_files(&[entry], options, &packages, None).unwrap();
        assert!(doc.starts_with("package main"));
    }
    if !packages.is_empty() {
        compare_discovery(entry, &packages, &results.1);
    }
    match results {
        (Ok(()), Ok(ir)) => {
            assert!(ir.contains("define i32 @main()"));
            ExitCode::SUCCESS
        }
        (Err(first), Err(second)) => {
            assert_eq!(first, second);
            let source = first.package.map_or(entry, |i| packages[i].source);
            verify_location(source, &first);
            match first.package {
                Some(id) => eprintln!("package {id}"),
                None => eprintln!("entry"),
            }
            ExitCode::from(2)
        }
        (a, b) => panic!("inconsistent compiler results: {a:?}, {:?}", b.err()),
    }
}
