//! Gives the finished program its logo.
fn main() {
    println!("cargo:rerun-if-changed=assets/velora-app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let mut about = winresource::WindowsResource::new();
        about.set_icon("assets/velora-app.ico").set("ProductName", "Velora").set("FileDescription", "Velora");
        if let Err(error) = about.compile() {
            println!("cargo:warning=The program has no logo: {error}");
        }
    }
}
