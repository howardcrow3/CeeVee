fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/store.m");
        cc::Build::new()
            .file("native/store.m")
            .flag("-fobjc-arc")
            // StoreKit 1 is deprecated in macOS 15 but still works; see the note in native/store.m.
            .flag("-Wno-deprecated-declarations")
            .compile("ceevee_store");
        println!("cargo:rustc-link-lib=framework=StoreKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
