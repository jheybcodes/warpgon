fn main() {
    // Windows gives programs a small stack, and scripts that call themselves need more
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }

    // puts the icon into the .exe, so File Explorer shows it
    println!("cargo:rerun-if-changed=icons/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .compile()
            .unwrap();
    }
}
