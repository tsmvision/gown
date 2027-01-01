use gownc::{check, emit_llvm};

#[test]
fn list_and_ring_owners_cannot_be_reused_after_a_move_or_during_write() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/list-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/list-moved.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/list-shared.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/ring-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/ring-shared.gown"),
            6,
            "E203",
        ),
    ] {
        let d = check(src).expect_err(src);
        assert_eq!((d.span.line, d.code), (line, code));
        assert_eq!(emit_llvm(src).unwrap_err(), d);
    }
}

#[test]
fn identities_are_private_and_handles_survive_owner_moves() {
    let app = include_str!("../../../tests/pass/go-list-ring.gown");
    let ir = emit_llvm(app).unwrap();
    assert!(ir.contains("call i64 @gown.internal.list.newIdentity()"));
    assert!(ir.contains("call void @buf.drop("));
    for op in ["list.newIdentity()", "list.grow()", "ring.read()"] {
        let src = format!(
            "package main\nimport (\"container/list\"; \"container/ring\")\nfunc main() {{ {op} }}"
        );
        let d = check(&src).unwrap_err();
        assert_eq!(d.code, "E101", "{op}: {d}");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
    let no_list = emit_llvm(
        "package main\nimport \"container/ring\"\nfunc main() { r:=ring.New(2); r.Next() }",
    )
    .unwrap();
    assert!(!no_list.contains("@list.nextID"));
}
