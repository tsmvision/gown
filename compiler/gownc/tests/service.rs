use gownc::{check, emit_llvm, emit_llvm_with, Options};

#[test]
fn recorder_does_not_link_transport() {
    let ir = emit_llvm(include_str!("../../../examples/http.gown")).unwrap();
    assert!(ir.contains("@http.serve("));
    assert!(!ir.contains("@gown_net_open("));
    assert!(!ir.contains("@task.launch.http"));
}

#[test]
fn bounded_service_reuses_the_recorder_dispatcher() {
    let src = include_str!("../../../examples/service.gown");
    let ir = emit_llvm_with(
        src,
        Options {
            pool_tasks: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(ir.contains("@gown.http.Server.Serve("));
    assert!(ir.contains("@gown.http.Server.Shutdown("));
    assert!(ir.contains("@gown.http.Get("));
    assert!(ir.contains("@task.entry.http.transport.worker"));
    assert!(ir.contains("@http.serve(ptr %mux, ptr %method, ptr %path, i1 true)"));
    assert!(ir.contains("@http.serve(ptr %mux, ptr %method, ptr %path, i1 false)"));
}

#[test]
fn service_consumes_mux_and_listener() {
    for after in ["http.NewServer(m)", "s.Serve(l); l.Close()"] {
        let src=format!("package main\nimport (\n\"net\"\n\"net/http\"\n)\nfunc main(){{var m http.ServeMux; var l net.Listener; s:=http.NewServer(m); {after}}}");
        let err = check(&src).unwrap_err();
        assert_eq!(err.code, "E204");
        assert_eq!(err, emit_llvm(&src).unwrap_err());
    }
}
