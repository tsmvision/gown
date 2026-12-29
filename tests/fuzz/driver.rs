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
    match results {
        (Ok(()), Ok(ir)) => {
            assert!(ir.contains("define i32 @main()"));
            ExitCode::SUCCESS
        }
        (Err(first), Err(second)) => {
            assert_eq!(first, second);
            let source = first.package.map_or(entry, |i| packages[i].source);
            let d = &first.diagnostic;
            assert!(!d.message.is_empty());
            assert!(located(source, d.span), "{first:?}");
            for (at, _) in &d.related {
                assert!(located(source, *at), "{first:?}");
            }
            match first.package {
                Some(id) => eprintln!("package {id}"),
                None => eprintln!("entry"),
            }
            ExitCode::from(2)
        }
        (a, b) => panic!("inconsistent compiler results: {a:?}, {:?}", b.err()),
    }
}
