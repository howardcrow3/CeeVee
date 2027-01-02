fn main() {
    // The Mac App Store build talks to StoreKit through native/store.m.
    #[cfg(feature = "mas")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/store.m");
        cc::Build::new()
            .file("native/store.m")
            .flag("-fobjc-arc")
            .compile("ceevee_store");
        println!("cargo:rustc-link-lib=framework=StoreKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
    tauri_build::build()
}
