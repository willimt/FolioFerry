fn main() {
    println!("cargo:rerun-if-changed=assets/icons/FolioFerry.ico");
    println!("cargo:rerun-if-changed=assets/windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icons/FolioFerry.ico")
            .set_manifest_file("assets/windows.manifest")
            .set("ProductName", "页渡 · FolioFerry")
            .set("FileDescription", "FolioFerry PDF Reader")
            .set("OriginalFilename", "FolioFerry.exe");
        resource
            .compile()
            .expect("Failed to embed Windows icon and version information");
    }
}
