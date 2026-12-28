fn main() {
    slint_build::compile("ui/main.slint").expect("the Slint files compile");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    // 32512 is the number the tray asks for. The manifest gives message boxes today's look.
    tauri_winres::WindowsResource::new()
        .set_icon_with_id("icons/icon.ico", "32512")
        .set("ProductName", "PkgMngr")
        .set("FileDescription", "PkgMngr")
        .set_manifest(MANIFEST)
        .compile()
        .expect("the icon is added");
}

const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;
