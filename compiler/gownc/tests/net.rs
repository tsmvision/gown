use gownc::{check, emit_llvm, emit_llvm_with, Options, Profile};

#[test]
fn native_and_pooled_owners_use_the_same_socket_boundary() {
    let src = include_str!("../../../tests/data/net/large.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown_net_open("));
    assert!(!ir.contains("@gown_task_try_pause("));
    let pool = emit_llvm_with(
        src,
        Options {
            pool_tasks: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(pool.contains("call i32 @gown_task_try_pause()"));
    assert!(pool.contains("call void @gown_task_submit(ptr @task.entry.send, ptr %p, i32 0)"));
    assert!(!emit_llvm("package main\nfunc main(){}")
        .unwrap()
        .contains("@gown_net_"));
}

#[test]
fn avoid_use_after_transfer_or_close() {
    for (body, kind) in [
        ("go work(c); c.Close()", "TCP connection"),
        ("c.Close(); c.Close()", "TCP connection"),
        ("l.Close(); l.Accept()", "TCP listener"),
    ] {
        let src=format!("package main\nimport \"net\"\nfunc work(c net.Conn){{}}\nfunc main(){{var c net.Conn; var l net.Listener; {body}}}");
        let e = check(&src).unwrap_err();
        assert_eq!(e.code, "E204");
        assert!(e.message.contains(kind));
        assert_eq!(e, emit_llvm(&src).unwrap_err());
    }
}

#[test]
fn repeated_transfers_close_by_value_or_by_scope() {
    let source = include_str!("../../../tests/data/net/close.gown");
    check(source).unwrap();
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("call ptr @gown_net_close(i64"));
    let conflict = "package main\nimport \"net\"\nfunc main(){var c net.Conn; p:=[]byte{42}; ref:=&mut c; c.Close(); ref.Write(p)}";
    let diagnostic = check(conflict).unwrap_err();
    assert_eq!(diagnostic.code, "E201");
    assert_eq!(emit_llvm(conflict).unwrap_err(), diagnostic);
}

#[test]
fn networking_requires_std_and_reserves_the_native_abi() {
    for profile in [Profile::Core, Profile::Alloc] {
        let src = "package main\nimport \"net\"\nfunc main(){}";
        assert_eq!(
            emit_llvm_with(
                src,
                Options {
                    profile,
                    ..Default::default()
                }
            )
            .unwrap_err()
            .code,
            "E302"
        );
    }
    let bad = "package main\nextern \"C\" {func gown_net_io() int}\nfunc main(){}";
    assert_eq!(check(bad).unwrap_err().code, "E301");
}
