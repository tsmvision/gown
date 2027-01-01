//! Compile the compatibility matrix as part of the normal host test suite.
use gownc::{check_with, emit_llvm_with, Options, Profile};
use std::{collections::BTreeSet, fs, path::Path};

const MATRIX: &str = include_str!("../../../docs/compatibility.md");
const SPEC: &str = include_str!("../../../docs/language.md");
const MANUAL: &str = include_str!("../../../docs/gown-one-page.md");
const ERRORS: &str = include_str!("../../../docs/diagnostics.md");

fn source(link: &str) -> String {
    let path = link.split_once("](").unwrap().1.strip_suffix(')').unwrap();
    assert!(
        path.starts_with("../examples/")
            || path.starts_with("../tests/pass/")
            || path.starts_with("../tests/fail/")
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    fs::read_to_string(root.join(path)).unwrap()
}

fn rows() -> impl Iterator<Item = Vec<&'static str>> {
    MATRIX
        .split_once("| Area | Productions | Accepted | Rejected | Code |")
        .unwrap()
        .1
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with("| "))
        .map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
}

#[test]
fn stable_examples_check_and_emit_or_report_the_same_error() {
    for row in rows() {
        let (good, bad) = (source(row[2]), source(row[3]));
        let accept = Options {
            library: good.starts_with("package native"),
            ..Default::default()
        };
        check_with(&good, accept).unwrap_or_else(|e| panic!("{}: {e}", row[0]));
        assert!(!emit_llvm_with(&good, accept).unwrap().is_empty());
        let mut reject = Options::default();
        if row[0] == "Profile limits" {
            reject.profile = Profile::Core;
        }
        let error = check_with(&bad, reject).expect_err(row[0]);
        assert_eq!(error.code, row[4], "{}", row[0]);
        assert!(error.span.line > 0 && error.span.column > 0 && !error.message.is_empty());
        assert_eq!(emit_llvm_with(&bad, reject).unwrap_err(), error);
    }
}

#[test]
fn every_published_production_and_error_has_a_case() {
    let grammar = |text: &'static str| {
        text.split_once("```ebnf")
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0
            .trim()
    };
    assert_eq!(grammar(SPEC), grammar(MANUAL));
    let productions: BTreeSet<_> = grammar(SPEC)
        .lines()
        .filter(|line| !line.starts_with(' '))
        .filter_map(|line| line.split_once(" =").map(|(lhs, _)| lhs.trim()))
        .collect();
    let covered: BTreeSet<_> = rows()
        .flat_map(|r| r[1].split_whitespace())
        .filter(|name| *name != "—")
        .collect();
    assert!(!productions.is_empty());
    assert_eq!(covered, productions);
    let errors: BTreeSet<_> = ERRORS
        .lines()
        .filter_map(|l| l.strip_prefix("| `"))
        .filter_map(|l| l.split_once('`').map(|p| p.0))
        .filter(|code| code.len() == 4 && code.starts_with('E'))
        .collect();
    let listed: BTreeSet<_> = MANUAL
        .lines()
        .filter_map(|l| l.strip_prefix("- `"))
        .filter_map(|l| l.split_once('`').map(|p| p.0))
        .filter(|code| code.len() == 4 && code.starts_with('E'))
        .collect();
    assert_eq!(errors, listed);
    assert_eq!(errors, rows().map(|row| row[4]).collect());
}
