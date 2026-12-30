// puts the icon into the .exe, so File Explorer shows it
fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .compile()
            .unwrap();
    }
}
