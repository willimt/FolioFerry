fn main() {
    println!("cargo:rerun-if-changed=assets/icons/PaperRipple.ico");
    println!("cargo:rerun-if-changed=assets/windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icons/PaperRipple.ico")
            .set_manifest_file("assets/windows.manifest")
            .set("ProductName", "PaperRipple")
            .set("FileDescription", "PaperRipple PDF Reader")
            .set("OriginalFilename", "paperripple.exe");
        resource
            .compile()
            .expect("Failed to embed Windows icon and version information");
    }
}
