//! Icono, nombre y versión del ejecutable de Windows.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/app/icon.ico");
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icons/app/icon.ico")
            .set("ProductName", "Lume Pad")
            .set("FileDescription", "Lume Pad")
            .set("LegalCopyright", "Licencia MIT")
            .set_language(0x0C0A);
        if let Err(error) = resource.compile() {
            println!("cargo:warning=El ejecutable irá sin icono: {error}");
        }
    }
}
