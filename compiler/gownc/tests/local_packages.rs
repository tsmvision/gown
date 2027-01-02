use gownc::{
    check_with_packages, emit_llvm_with_packages, Options, Package, PackageDiagnostic, Profile,
};

const MAIN: &str = include_str!("../../../examples/local/main.gown");
const COUNTER: Package<'static> = Package {
    path: "demo/counter",
    source: include_str!("../../../examples/local/counter.gown"),
};
const MATH: Package<'static> = Package {
    path: "demo/math",
    source: include_str!("../../../examples/local/math.gown"),
};

fn reject(src: &str, files: &[Package<'_>], file: Option<usize>, code: &str) -> PackageDiagnostic {
    let opts = Options::default();
    let e = check_with_packages(src, opts, files).expect_err(src);
    assert_eq!(e, emit_llvm_with_packages(src, opts, files).unwrap_err());
    assert_eq!(e.package, file, "{e:?}");
    assert_eq!(e.diagnostic.code, code, "{e:?}");
    e
}

#[test]
fn imports_have_private_names_and_share_reachable_definitions() {
    let unused = Package {
        path: "demo/unused",
        source: "invalid",
    };
    for files in [[MATH, COUNTER, unused], [COUNTER, MATH, unused]] {
        let ir = emit_llvm_with_packages(MAIN, Options::default(), &files).unwrap();
        assert_eq!(
            ir.lines()
                .filter(|l| l.starts_with("define ") && l.contains(".Add("))
                .count(),
            1
        );
        assert!(!ir.contains("demo/math"));
        let d = reject(
            &MAIN.replace("counter.Double", "counter.twice"),
            &files,
            None,
            "E101",
        );
        assert!(d.diagnostic.message.contains("twice"));
        reject(&MAIN.replace("&mut n", "n"), &files, None, "E203");
    }
    let source = "package main\nimport (a \"x/math\"; b \"y/math\")\nfunc main() { println(a.Add(1, b.Add(2, 3))) }";
    let a = Package {
        path: "x/math",
        ..MATH
    };
    let b = Package {
        path: "y/math",
        ..MATH
    };
    let ir = emit_llvm_with_packages(source, Options::default(), &[a, b]).unwrap();
    assert!(ir.contains("@gown.local.0.Add(") && ir.contains("@gown.local.1.Add("));
    reject(&source.replace("b \"y/", "a \"y/"), &[a, b], None, "E101");
}

#[test]
fn invalid_packages_report_their_own_source_and_cannot_replace_builtins() {
    let missing = reject(MAIN, &[COUNTER], Some(0), "E101");
    assert_eq!(missing.diagnostic.span.line, 3);
    let cycle = Package {
        source: "package math\nimport \"demo/counter\"",
        ..MATH
    };
    let d = reject(MAIN, &[COUNTER, cycle], Some(1), "E101");
    assert!(d.diagnostic.message.contains("cycle"));
    assert_eq!(d.diagnostic.span.line, 2);
    for path in [
        "slices",
        "strconv",
        "strings",
        "encoding/json",
        "../counter",
        "abs//bad",
        "/counter",
        "demo/./counter",
    ] {
        reject(MAIN, &[Package { path, ..COUNTER }], Some(0), "E101");
    }
    reject(MAIN, &[COUNTER, COUNTER], Some(1), "E101");
    for (source, code) in [
        ("package other", "E101"),
        ("package math\nfunc Bad( {", "E002"),
        ("package math\nfunc Bad() { var a [1]int; a[1]++ }", "E104"),
        (
            "package math\nfunc hidden() { a := []int{1}; b := a; println(len(a)) }",
            "E204",
        ),
        (
            "package math\nfunc hidden() &[]int { a := []int{1}; return a[:] }",
            "E205",
        ),
        ("package math\nextern \"C\" { func f() }", "E301"),
    ] {
        reject(MAIN, &[COUNTER, Package { source, ..MATH }], Some(1), code);
    }
}

#[test]
fn wrong_standard_arguments_and_profiles_point_to_the_importer() {
    let entry = "package main\nimport \"app/env\"\nfunc main() {}";
    let files = [Package {
        path: "app/env",
        source: "package env\nimport \"os\"\nfunc bad() { os.Getenv(3) }",
    }];
    let error = reject(entry, &files, Some(0), "E102");
    assert!(error.diagnostic.standard.is_none());
    assert_eq!(error.diagnostic.span.line, 3);
    let options = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    let error = check_with_packages(entry, options, &files).unwrap_err();
    assert_eq!(
        error,
        emit_llvm_with_packages(entry, options, &files).unwrap_err()
    );
    assert_eq!(error.package, Some(0));
    assert!(error.diagnostic.standard.is_none());
    assert_eq!(
        (error.diagnostic.code, error.diagnostic.span.line),
        ("E302", 2)
    );
}

#[test]
fn imported_views_retain_their_source_and_profiles_apply_to_dependencies() {
    let source = "package main\nimport \"test/view\"\nfunc main() { a := []int{1}; v := view.All(a); a[0]++; println(len(v)) }";
    let view = Package {
        path: "test/view",
        source: "package view\nfunc All(a &[]int) &[]int { return a }",
    };
    reject(source, &[view], None, "E201");
    check_with_packages(
        &source.replace("a[0]++; println(len(v))", "println(len(v)); a[0]++"),
        Options::default(),
        &[view],
    )
    .unwrap();
    let core = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    let d = check_with_packages(source, core, &[view]).unwrap_err();
    assert_eq!(d.package, Some(0));
    assert_eq!(d.diagnostic.code, "E302");
    let ir = emit_llvm_with_packages(
        &MAIN.replace("println(m.Add(n, 4))", "m.Add(n, 4)"),
        core,
        &[COUNTER, MATH],
    )
    .unwrap();
    assert!(!ir.contains("@calloc") && !ir.contains("@printf"));
}

const VALUES: Package<'static> = Package {
    path: "demo/values",
    source: include_str!("../../../examples/local/values.gown"),
};
const GENERIC: &str = include_str!("../../../examples/local/generic.gown");

#[test]
fn typed_imports_preserve_specializations_and_argument_evaluation() {
    let opts = Options::default();
    let ir = emit_llvm_with_packages(GENERIC, opts, &[VALUES]).unwrap();
    assert!(!ir.contains("Raise.bool"));
    assert!(ir.contains("call i64 @gown.local.0.Max.int("));
    assert!(ir.contains("call void @gown.local.0.Raise.uint32("));
    assert!(ir.contains("call i64 @gown.local.0.Same.bool("));
    let alias = GENERIC
        .replace("v \"demo", "other \"demo")
        .replace("v.", "other.");
    assert_eq!(
        emit_llvm_with_packages(&alias, opts, &[VALUES]).unwrap(),
        ir
    );
    let middle = Package {
        path: "demo/helper",
        source:
            "package helper\nimport m \"demo/values\"\nfunc N(n int) int { return m.Max(n, 7) }",
    };
    let src = "package main
import (v \"demo/values\"; \"demo/helper\")
func Index(count &mut int) int { *count++; return 0 }
func main() {
    a := [1]int{1}
    var count int
    v.Raise(&mut a[Index(&mut count)], helper.N(42))
    v.Same(a[0], a[0])
}";
    let ir = emit_llvm_with_packages(
        src,
        Options {
            profile: Profile::Core,
            ..opts
        },
        &[VALUES, middle],
    )
    .unwrap();
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 1);
    assert_eq!(
        ir.matches("define internal i64 @gown.local.0.Max.int(")
            .count(),
        1
    );
    assert!(!ir.contains("@calloc"));
}

#[test]
fn constraint_errors_point_to_the_caller_and_bad_bodies_to_the_package() {
    for call in ["v.Max(true, false)", "v.Max[bool](true, false)"] {
        let src = GENERIC.replace("v.Max[int64](42, 7)", call);
        let d = reject(&src, &[VALUES], None, "E102").diagnostic;
        assert_eq!((d.span.line, d.related[0].0.line), (7, 3));
        assert!(d.message.contains("v.Max") && !d.message.contains("local."));
        assert!(d.related[0].1.contains("int | uint32"));
    }
    let bad = Package {
        source: "package values\nfunc Bad[T int | bool](a, b T) bool { return a < b }",
        ..VALUES
    };
    let d = reject(GENERIC, &[bad], Some(0), "E102").diagnostic;
    assert_eq!(d.span.line, 2);
    assert!(d.related.iter().any(|(_, note)| note.contains("Bad[bool]")));
    let private = Package {
        source: "package values\nfunc max[T int](a T) T { return a }\nfunc Value(n int) int { return max(n) }",
        ..VALUES
    };
    for (call, code) in [
        ("v.max(1)", "E101"),
        ("v.max[int](1)", "E101"),
        ("v.Value[int](1)", "E102"),
    ] {
        let src = format!("package main\nimport v \"demo/values\"\nfunc main() {{ {call} }}");
        reject(&src, &[private], None, code);
    }
}

#[test]
fn imported_generics_check_aliasing_and_permissions_before_emission() {
    for (before, after, code) in [
        ("v.Raise(&mut n", "v.Raise(n", "E203"),
        ("v.Raise[uint32](&mut word", "v.Raise[uint32](word", "E203"),
        ("v.Same(word, word)", "v.Same(&mut word, word)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[uint32](42, 7)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[int](42)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[byte](42, 7)", "E002"),
        ("v.Max[int64](42, 7)", "v.Max()", "E102"),
        ("v.Raise(&mut n", "r := &n; v.Raise(&mut n", "E201"),
    ] {
        let src = GENERIC.replace(before, after).replace(
            "println(n)",
            if code == "E201" {
                "println(*r)"
            } else {
                "println(n)"
            },
        );
        reject(&src, &[VALUES], None, code);
    }
    let values = Package {
        source: "package values\nfunc Swap[T any](a, b &mut T) { *a, *b = *b, *a }",
        ..VALUES
    };
    for call in ["values.Swap", "values.Swap[int64]"] {
        let src = format!("package main\nimport \"demo/values\"\nfunc main() {{ n := 0; {call}(&mut n, &mut n) }}");
        reject(&src, &[values], None, "E201");
    }
}

const RECORDS: &str = include_str!("../../../examples/local/records.gown");
const TICKETS: Package<'static> = Package {
    path: "demo/tickets",
    source: include_str!("../../../examples/local/tickets.gown"),
};

#[test]
fn imported_owners_keep_methods_and_reject_invalid_transfers() {
    let ir = emit_llvm_with_packages(RECORDS, Options::default(), &[TICKETS]).unwrap();
    assert!(ir.contains("%record.0 = type { i32, i64 }"));
    assert!(ir.contains("%record.1 = type { i64 }"));
    assert_eq!(
        ir.matches("define internal void @gown.cleanup.0(").count(),
        1
    );
    assert!(ir.contains("call void @gown.method.0.Use("));
    assert!(!ir.contains("@gown.cleanup.1("));
    for (before, after, code) in [
        ("consume(first)", "consume(first); first.Use()", "E204"),
        (
            "first.Use()",
            "r := &first.ID; first.Use(); println(*r)",
            "E201",
        ),
        ("first.Use()", "first.Release()", "E206"),
        ("first.Use()", "first.count++", "E101"),
        ("first.Use()", "first.hidden()", "E101"),
        ("Label: \"first\"", "count: 3", "E101"),
        ("t.Ticket{ID:", "t.private{ID:", "E101"),
        ("consume(first)", "consume(stub)", "E102"),
        (
            "func main()",
            "func (x &t.Ticket) Extra() {}\nfunc main()",
            "E102",
        ),
        ("var next t.Ticket", "var next Ticket", "E102"),
    ] {
        let def = format!(
            "{}\ntype private struct {{ ID uint32 }}\nfunc (t &Ticket) hidden() {{}}",
            TICKETS.source
        );
        let files = [Package {
            source: &def,
            ..TICKETS
        }];
        let e = reject(&RECORDS.replace(before, after), &files, None, code);
        if code == "E206" {
            assert!(e.diagnostic.related.is_empty());
        }
    }
}

#[test]
fn equal_layouts_have_distinct_identities_and_diagnostics_use_aliases() {
    let a = Package {
        path: "left/item",
        source: "package item\ntype Item struct { N int }\nfunc Read(r &Item) int { return r.N }\nfunc (r &Item) Get() int { return r.N }",
    };
    let b = Package {
        path: "right/item",
        ..a
    };
    let src = "package main
import (a \"left/item\"; b \"right/item\")
type Item struct { N int }
func main() {
    x := a.Item{N: 42}
    y := b.Item{N: 7}
    var z Item
    println(a.Read(x))
    println(y.Get())
}";
    for files in [[a, b], [b, a]] {
        let ir = emit_llvm_with_packages(src, Options::default(), &files).unwrap();
        for i in 0..3 {
            assert!(ir.contains(&format!("%record.{i} = type {{ i64 }}")));
        }
        let d = reject(&src.replace("a.Read(x)", "a.Read(y)"), &files, None, "E102");
        assert!(d.diagnostic.message.contains("a.Item") && d.diagnostic.message.contains("b.Item"));
        reject(&src.replace("a.Read(x)", "a.Read(z)"), &files, None, "E102");
        reject(
            &src.replace("println(y.Get())", "x = y"),
            &files,
            None,
            "E102",
        );
    }
}

#[test]
fn shared_records_keep_one_identity_across_transitive_signatures() {
    let mid = Package {
        path: "demo/store",
        source: "package store\nimport \"demo/tickets\"\nfunc Load() tickets.Ticket { return tickets.Issue(7, \"ok\") }",
    };
    let source = "package main\nimport \"demo/store\"\nfunc main() { x := store.Load(); x.Use(); println(x.ID); println(x.Count()) }";
    let files = [mid, TICKETS];
    let ir = emit_llvm_with_packages(source, Options::default(), &files).unwrap();
    assert_eq!(ir.matches("define internal void @gown.cleanup.").count(), 1);
    reject(&source.replace("x.ID", "x.count"), &files, None, "E101");
    reject(
        &source.replace("x :=", "var x tickets.Ticket ="),
        &files,
        None,
        "E101",
    );
    let direct = source
        .replace("func main", "import t \"demo/tickets\"\nfunc main")
        .replace("x :=", "var x t.Ticket =");
    check_with_packages(&direct, Options::default(), &files).unwrap();
    let json = direct
        .replace("func main", "import \"encoding/json\"\nfunc main")
        .replace("x.Use()", "data := []byte{}; json.Unmarshal(data, &mut x)");
    let d = reject(&json, &files, None, "E102");
    assert!(d.diagnostic.message.contains("declaring package"));
}

#[test]
fn imported_c_layouts_retain_their_abi_under_core() {
    let library = Package {
        path: "device/packet",
        source: "package packet\n@repr(C)\ntype Packet struct { Tag uint32; Offset int64 }",
    };
    let src = "package bridge\nimport p \"device/packet\"\nexport \"C\" func adjust(x &mut p.Packet) { x.Tag++ }";
    let opts = Options {
        profile: Profile::Core,
        library: true,
        ..Options::default()
    };
    let ir = emit_llvm_with_packages(src, opts, &[library]).unwrap();
    assert!(ir.contains("%record.0 = type { i32, i64 }") && !ir.contains("@calloc"));
    let private = library.source.replace("@repr(C)", "");
    let files = [Package {
        source: &private,
        ..library
    }];
    let e = check_with_packages(src, opts, &files).unwrap_err();
    assert_eq!(e, emit_llvm_with_packages(src, opts, &files).unwrap_err());
    assert_eq!(e.diagnostic.code, "E301");
}

#[test]
fn imported_cleanup_consumes_the_owner_and_keeps_its_method_private_when_requested() {
    let src = r#"package main
import device "demo/unit"
func main() {
    var unit device.Port
    err := unit.Finish()
    println(err)
}"#;
    let pkg = Package {
        path: "demo/unit",
        source: "package unit\n@drop(Finish) type Port struct { ID int }\nfunc (p &Port) Finish() error { return nil }"
    };
    let ir = emit_llvm_with_packages(src, Options::default(), &[pkg]).unwrap();
    assert_eq!(ir.matches("call %error @gown.method.0.Finish(").count(), 2);
    reject(
        &src.replace("println(err)", "unit.Finish()"),
        &[pkg],
        None,
        "E204",
    );
    let private = pkg.source.replace("Finish", "finish");
    let hidden = Package {
        source: &private,
        ..pkg
    };
    reject(&src.replace("Finish", "finish"), &[hidden], None, "E101");
}

#[test]
fn imported_function_callbacks_share_a_symbol_across_aliases_and_dependencies() {
    let entry = include_str!("../../../examples/local/callbacks.gown");
    let dispatch = Package {
        path: "demo/dispatch",
        source: include_str!("../../../examples/local/dispatch.gown"),
    };
    for (files, id) in [([MATH, dispatch], 0), ([dispatch, MATH], 1)] {
        let ir = emit_llvm_with_packages(entry, Options::default(), &files).unwrap();
        let target = format!("@gown.local.{id}.Add");
        assert_eq!(ir.matches(&format!("ptr {target}")).count(), 2);
        assert_eq!(
            ir.matches(&format!("define internal i64 {target}")).count(),
            1
        );
        let other = entry
            .replace("m \"demo/math\"", "ops \"demo/math\"")
            .replace("m.Add", "ops.Add");
        assert_eq!(
            emit_llvm_with_packages(&other, Options::default(), &files).unwrap(),
            ir
        );
    }
    let via = dispatch.source.replace("numbers.Add", "numbers.missing");
    let d = reject(
        entry,
        &[
            MATH,
            Package {
                source: &via,
                ..dispatch
            },
        ],
        Some(1),
        "E101",
    );
    assert!(d.diagnostic.message.contains("numbers.missing"));
    assert!(!d.diagnostic.message.contains("local."));
}

#[test]
fn imported_callback_signatures_and_visibility_are_checked_at_the_argument() {
    let entry = r#"package main
import ops "demo/math"
func apply(fn func(int, int) int) int { return fn(19, 23) }
func main() { println(apply(ops.Add)) }"#;
    for (source, member, code) in [
        ("func add(x, y int) int { return x + y }", "add", "E101"),
        ("func Add(x, y int) {}", "Add", "E102"),
        ("func Add(x, y int) uint32 { return 1 }", "Add", "E102"),
        ("func Add(x, y &int) int { return *x + *y }", "Add", "E102"),
        (
            "func Add[T uint32](x, y T) T { return x + y }",
            "Add",
            "E102",
        ),
        ("const Add = 2", "Add", "E101"),
    ] {
        let source = format!("package math\n{source}");
        let arg = format!("ops.{member}");
        let e = reject(
            &entry.replace("ops.Add", &arg),
            &[Package {
                source: &source,
                ..MATH
            }],
            None,
            code,
        );
        assert_eq!(e.diagnostic.span.line, 4);
        assert!(e.diagnostic.message.contains(&arg), "{e:?}");
        assert!(!e.diagnostic.message.contains("local."));
        if code == "E102" && !source.contains("[T") {
            assert_eq!(e.diagnostic.related[0].0.line, 2);
            assert!(e.diagnostic.related[0]
                .1
                .starts_with("imported here as func("));
            let help = e.diagnostic.help.as_deref().unwrap();
            if source.contains("&int") {
                assert_eq!(help, "callback input 1 requires 'int', found '&int'");
            } else {
                assert!(help.contains("expected callback result 'int'"));
            }
        }
    }
    let a = Package {
        path: "x/math",
        source: "package math\nfunc Done() {}",
    };
    let b = Package {
        path: "y/math",
        ..a
    };
    let src = "package main\nimport (a \"x/math\"; b \"y/math\")\nfunc call(done func()) { done() }\nfunc main() { call(a.Done); call(b.Done) }";
    let ir = emit_llvm_with_packages(src, Options::default(), &[a, b]).unwrap();
    assert!(ir.contains("ptr @gown.local.0.Done") && ir.contains("ptr @gown.local.1.Done"));
}

#[test]
fn imported_generic_callbacks_preserve_aliases_permissions_and_constraint_notes() {
    let entry = r#"package main
import v "demo/values"
func choose(f func(uint32, uint32) uint32) uint32 { return f(0, 4294967295) }
func main() { println(choose(v.Max)) }"#;
    let ir = emit_llvm_with_packages(entry, Options::default(), &[VALUES]).unwrap();
    assert!(ir.contains("ptr @gown.local.0.Max.uint32"));
    assert!(!ir.contains("ptr @gown.local.0.Max.int"));
    for member in ["v.Raise", "v.Same"] {
        let d = reject(&entry.replace("v.Max", member), &[VALUES], None, "E102");
        assert!(d.diagnostic.message.contains(member));
        assert!(!d.diagnostic.message.contains("local."));
        assert_eq!(d.diagnostic.related[0].0.line, 2);
    }
    let other = Package {
        path: "demo/pick",
        source: r#"package pick
import v "demo/values"
func use(f func(int, int) int) int { return f(-1, 7) }
func Pick() int { return use(v.Max) }"#,
    };
    let main = "package main\nimport \"demo/pick\"\nfunc main() { println(pick.Pick()) }";
    let ir = emit_llvm_with_packages(main, Options::default(), &[other, VALUES]).unwrap();
    assert!(ir.contains("ptr @gown.local.1.Max.int"));
}

#[derive(Default)]
struct Loader {
    calls: Vec<String>,
    replacement: Option<&'static str>,
}

impl gownc::PackageLoader for Loader {
    fn load(&mut self, name: &str) -> Result<&str, String> {
        self.calls.push(name.to_owned());
        match name {
            "demo/counter" => Ok(COUNTER.source),
            "demo/math" => Ok(self.replacement.unwrap_or(MATH.source)),
            _ => Err("missing test source".into()),
        }
    }
}

#[test]
fn discovery_uses_the_existing_graph_and_preserves_explicit_mappings() {
    let opts = Options::default();
    for files in [&[][..], &[COUNTER][..], &[MATH][..], &[COUNTER, MATH][..]] {
        let mut loader = Loader::default();
        let discovered =
            gownc::emit_llvm_with_loader(MAIN, opts, files, Some(&mut loader)).unwrap();
        let mut expected = files.to_vec();
        for name in &loader.calls {
            expected.push(if name == COUNTER.path { COUNTER } else { MATH });
        }
        assert_eq!(expected.len(), 2);
        assert_eq!(
            discovered,
            emit_llvm_with_packages(MAIN, opts, &expected).unwrap()
        );
        assert_eq!(
            loader.calls,
            [COUNTER.path, MATH.path]
                .into_iter()
                .filter(|p| !files.iter().any(|f| f.path == *p))
                .collect::<Vec<_>>()
        );
    }
    let mut loader = Loader::default();
    for name in [
        "cmp",
        "database/sql",
        "context",
        "time",
        "time/tzdata",
        "sync",
        "net/http",
        "net/http/httptest",
        "bufio",
        "io",
        "os",
        "fmt",
        "errors",
        "encoding/json",
        "bytes",
        "slices",
        "strconv",
        "strings",
    ] {
        let src = format!("package lib\nimport \"{name}\"\n");
        gownc::check_with_loader(
            &src,
            Options {
                library: true,
                ..opts
            },
            &[],
            Some(&mut loader),
        )
        .unwrap();
    }
    for path in [
        "", ".", "..", "/a", "a/", "a//b", "a/./b", "../b", "a/../b", "a b", "a:b", "a\\\\b",
    ] {
        let src = format!("package main\nimport \"{path}\"\nfunc main() {{}}");
        let err = gownc::check_with_loader(&src, opts, &[], Some(&mut loader)).unwrap_err();
        assert_eq!(
            (err.package, err.diagnostic.code, err.diagnostic.span.line),
            (None, "E101", 2)
        );
    }
    assert!(loader.calls.is_empty());
}

#[test]
fn discovered_diagnostics_use_the_correct_file_and_block_emission() {
    for (src, code, line) in [
        ("package math\nimport \"demo/counter\"\n", "E101", 2),
        ("package math\nimport \"demo/missing\"\n", "E101", 2),
        ("package other\n", "E101", 1),
        (
            "package math\nfunc f() { a := []int{1}; b := a; println(len(a)) }",
            "E204",
            2,
        ),
    ] {
        let opts = Options::default();
        for files in [&[][..], &[COUNTER][..]] {
            let mut loader = Loader {
                replacement: Some(src),
                ..Loader::default()
            };
            let e = gownc::check_with_loader(MAIN, opts, files, Some(&mut loader)).unwrap_err();
            loader.calls.clear();
            assert_eq!(
                e,
                gownc::emit_llvm_with_loader(MAIN, opts, files, Some(&mut loader)).unwrap_err()
            );
            assert_eq!(
                (e.package, e.diagnostic.code, e.diagnostic.span.line),
                (Some(1), code, line)
            );
        }
    }
}

#[test]
fn package_predicate_results_survive_qualification_and_forwarding() {
    let rules = Package {
        path: "demo/rules",
        source: r#"package rules
func Even(x int) bool { return x % 2 == 0 }
func Number(x int) int { return x }
func Apply(test func(int) bool) bool { return test(6) }"#,
    };
    let src = r#"package main
import r "demo/rules"
func pass(f func(int) bool) bool { return r.Apply(f) }
func main() { if pass(r.Even) { println(1) } }"#;
    let ir = emit_llvm_with_packages(src, Options::default(), &[rules]).unwrap();
    assert!(ir.contains("ptr @gown.local.0.Even") && ir.contains("@gown.local.0.Apply(ptr %a0)"));
    let d = reject(&src.replace("r.Even", "r.Number"), &[rules], None, "E102");
    assert!(d.diagnostic.message.contains("func(int) bool"));
}

#[test]
fn bundled_ordering_links_once_across_the_entry_and_local_dependency() {
    let src = r#"package main
import (v "demo/values"; c "cmp")
func Less(a, b int) bool { return false }
func main() {
    var a uint32 = 4294967295
    if c.Less[uint32](0, a) { v.Max(a, 1) }
    c.Compare(-7, 42)
}"#;
    let opts = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    let ir = emit_llvm_with_packages(src, opts, &[VALUES]).unwrap();
    for function in ["Compare", "Less"] {
        for ty in ["int", "uint32"] {
            let symbol = format!("define internal i64 @gown.cmp.{function}.{ty}(");
            assert_eq!(ir.matches(&symbol).count(), 1, "{symbol}");
        }
    }
    assert!(!ir.contains("call i64 @gown.Less("));
    assert!(!ir.contains("@calloc"));
}

#[test]
fn a_saved_sequence_result_identifies_the_call_in_its_own_file() {
    let main = "package main\nimport m \"demo/find\"\nfunc main() {println(m.Probe())}";
    let dep = Package {
        path: "demo/find",
        source: "package find\nimport t \"strings\"\nfunc Probe() int {\n    pos := t.Index(\"λ\", \"x\")\n    s := \"abc\"\n    return s[pos]\n}",
    };
    for (i, files) in [[dep, MATH], [MATH, dep]].iter().enumerate() {
        let d = reject(main, files, Some(i), "E104").diagnostic;
        assert_eq!((d.span.line, d.span.column), (6, 12));
        let (at, note) = &d.related[0];
        assert_eq!((at.line, at.column), (4, 12));
        assert!(note.contains("strings.Index returns -1"));
    }
    let good = dep.source.replace("\"x\"", "\"λ\"");
    check_with_packages(
        main,
        Options::default(),
        &[Package {
            source: &good,
            ..dep
        }],
    )
    .unwrap();
}

#[test]
fn explicit_generic_callbacks_keep_the_import_name_and_constraint_location() {
    let entry = r#"package main
import v "demo/values"
func selectMax(f func(uint32, uint32) uint32) uint32 { return f(42, 7) }
func pick[W uint32](x W) uint32 { return selectMax(v.Max[W]) }
func main() { println(pick[uint32](0)) }"#;
    let emit =
        |source: &str| emit_llvm_with_packages(source, Options::default(), &[VALUES]).unwrap();
    assert_eq!(emit(entry), emit(&entry.replace("Max[W]", "Max")));
    assert_eq!(emit(entry), emit(&entry.replace("Max[W]", "Max[uint32]")));
    for arg in [
        "v.Max[int]",
        "v.Max[bool]",
        "v.Raise[uint32]",
        "v.Bounds[uint32]",
    ] {
        let d = reject(&entry.replace("v.Max[W]", arg), &[VALUES], None, "E102").diagnostic;
        assert!(
            d.message.contains("v.") && !d.message.contains("local."),
            "{d}"
        );
        assert_eq!(d.related[0].0.line, 2);
        assert!(d.related[1].1.contains("pick[uint32]"));
    }
}

#[test]
fn callback_prefixes_keep_package_origin_and_borrowing_on_inferred_calls() {
    let package = Package {
        path: "demo/guard",
        source: r#"package guard
func Change[T any](f func(int) bool, dst &mut T, next T) {
    if f(0) { *dst = next }
}
func Yes(x int) bool { return true }
func Number(x int) int { return x }"#,
    };
    let entry = r#"package main
import g "demo/guard"
func apply(test func(int) bool, n &mut uint32) { g.Change(test,n,42) }
func main() { var n uint32; apply(g.Yes,&mut n); g.Change(g.Yes,&mut n,7) }"#;
    let emit = |s: &str| emit_llvm_with_packages(s, Options::default(), &[package]).unwrap();
    let ir = emit(entry);
    assert!(ir.contains("call void @gown.local.0.Change.uint32(ptr %a0, ptr %a1, i32 42)"));
    assert_eq!(ir, emit(&entry.replace("g.Change(", "g.Change[uint32](")));
    let d = reject(
        &entry.replace("g.Change(g.Yes,", "g.Change(g.Number,"),
        &[package],
        None,
        "E102",
    )
    .diagnostic;
    assert!(d.message.contains("g.Number"));
    reject(
        &entry.replace("g.Change(g.Yes,&mut n", "g.Change(g.Yes,n"),
        &[package],
        None,
        "E203",
    );
}

#[test]
fn dependent_callback_inputs_and_results_cross_mapped_packages() {
    let higher = Package {
        path: "demo/higher",
        source: r#"package higher
func Select[W int | uint32](order func(W, W) W, x, y W) W { return order(x, y) }
func Produce[T any](read func(int) T, fallback T) T { return read(42) }"#,
    };
    let main = r#"package main
import (h "demo/higher"; v "demo/values")
func one(n int) bool {return n == 1}
func main() {
    var word uint32 = 42
    println(h.Select(v.Max,word,7))
    if h.Produce(one,false) { println(1) }
}"#;
    for files in [[higher, VALUES], [VALUES, higher]] {
        let emit = |s: &str| emit_llvm_with_packages(s, Options::default(), &files).unwrap();
        let ir = emit(main);
        assert_eq!(
            ir,
            emit(
                &main
                    .replace("h.Select(v.Max,", "h.Select[uint32](v.Max[uint32],")
                    .replace("h.Produce(", "h.Produce[bool](")
            )
        );
        assert!(
            ir.contains(".Select.uint32(ptr @gown.local.")
                && ir.contains(".Produce.bool(ptr @gown.one")
        );
        let d = reject(&main.replace("v.Max,", "v.Max[int],"), &files, None, "E102").diagnostic;
        assert!(
            d.message.contains("v.Max[int]") && d.message.contains("func(uint32, uint32) uint32")
        );
        reject(&main.replace("one,false", "one,0"), &files, None, "E102");
    }
}

#[test]
fn infer_from_mapped_callbacks_in_either_package_order() {
    let api = Package {
        path: "lib/api",
        source: r#"package api
func Apply[T any](step func(T) T) T { var zero T; return step(zero) }
func Read[T any](read func() T) T { return read() }"#,
    };
    let values = Package {
        path: "lib/values",
        source: r#"package values
func Get() uint32 { return 42 }
func Flip(x bool) bool { return !x }
func Same[V any](x V) V { return x }"#,
    };
    let src = r#"package main
import a "lib/api"
import v "lib/values"
func main() { if a.Apply(v.Flip) { println(a.Read(v.Get)) } }"#;
    for files in [[api, values], [values, api]] {
        let explicit = src
            .replace("a.Apply(", "a.Apply[bool](")
            .replace("a.Read(", "a.Read[uint32](");
        let ir = |text| emit_llvm_with_packages(text, Options::default(), &files).unwrap();
        assert_eq!(ir(src), ir(&explicit));
        let err = reject(&src.replace("v.Flip", "v.Same"), &files, None, "E102").diagnostic;
        assert!(err.message.contains("a.Apply") && !err.message.contains("local."));
        assert_eq!(err.related[0].0.line, 2);
        assert!(err.help.unwrap().contains("a.Apply[int]"));
        reject(&src.replace("v.Flip", "v.missing"), &files, None, "E101");
    }
}

#[test]
fn nested_multipart_uses_one_checked_reader_type_across_packages() {
    let helper = Package {
        path: "demo/part",
        source: r#"package part
import m "mime/multipart"
func Close(p &mut m.Part) error { return p.Close() }"#,
    };
    let source = r#"package main
import ("demo/part"; "mime/multipart")
func main() { var p multipart.Part; println(part.Close(&mut p)) }"#;
    let ir = emit_llvm_with_packages(source, Options::default(), &[helper]).unwrap();
    assert_eq!(ir.matches("@gown.multipart.NewReader(").count(), 1);
    let bad = include_str!("../../../tests/fail/multipart-moved.gown");
    let err = reject(bad, &[], None, "E204");
    assert_eq!(err.diagnostic.span.line, 8);
    reject(
        &source.replace("p multipart.Part", "p multipart.Reader"),
        &[helper],
        None,
        "E102",
    );
    assert!(!gownc::is_local_package_path("mime/multipart"));
}
