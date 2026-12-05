use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Reserve 8 MiB for the CLI's main thread so the parser can reach its
        // nesting limit even in debug builds. Windows commits pages on demand.
        println!("cargo::rustc-link-arg-bin=rahul-tex=/STACK:8388608");
    }
}
