fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/tray-32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");
    println!("cargo:rerun-if-changed=icons/128x128@2x.png");
    #[cfg(windows)]
    {
        let mut resource = winres::WindowsResource::new();
        if let Some(rc) = std::env::var_os("RC") {
            if let Some(directory) = std::path::Path::new(&rc).parent() {
                resource.set_toolkit_path(&directory.to_string_lossy());
            }
        }
        resource
            .set_manifest_file("app.manifest")
            .set_icon("icons/icon.ico")
            .set("ProductName", "Cliply")
            .set("FileDescription", "Cliply 剪贴板管理器")
            .compile()
            .expect("无法编译 Cliply Windows 资源");
    }
}
