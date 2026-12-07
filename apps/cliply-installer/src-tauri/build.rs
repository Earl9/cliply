fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=payload/cliply.exe.gz");
    println!("cargo:rerun-if-changed=payload/cliply.ico");
    println!("cargo:rerun-if-env-changed=CLIPLY_INSTALLER_TEST_MANIFEST");
    println!("cargo:rustc-check-cfg=cfg(cliply_installer_test)");
    let test_mode = std::env::var("CLIPLY_INSTALLER_TEST_MANIFEST").as_deref() == Ok("1");
    if test_mode {
        println!("cargo:rustc-cfg=cliply_installer_test");
    }

    #[cfg(windows)]
    {
        let execution_level = if test_mode {
            "asInvoker"
        } else {
            "requireAdministrator"
        };
        let manifest = format!(
            r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{execution_level}" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
  </windowsSettings></application>
</assembly>
"#
        );
        let mut resource = winres::WindowsResource::new();
        if let Some(rc) = std::env::var_os("RC") {
            if let Some(directory) = std::path::Path::new(&rc).parent() {
                resource.set_toolkit_path(&directory.to_string_lossy());
            }
        }
        resource
            .set_icon("icons/icon.ico")
            .set_manifest(&manifest)
            .set("ProductName", "Cliply")
            .set("FileDescription", "Cliply 安装程序")
            .compile()
            .expect("无法编译安装程序 Windows 资源");
    }
}
