fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // A debug build can exhaust the default Windows main stack while
    // lowering a standard package. Reserve space only for the compiler CLI.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let flag = match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => "/STACK:8388608",
            Ok("gnu") => "-Wl,--stack,8388608",
            _ => return,
        };
        println!("cargo:rustc-link-arg-bin=gown={flag}");
    }
}
