// Windows only: puts the app icon, version info and the DPI-aware manifest
// inside MyShoot.exe, so the single file is all a user needs.
fn main() {
    println!("cargo:rerun-if-changed=assets/myshoot.ico");
    println!("cargo:rerun-if-changed=packaging/windows/myshoot.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/myshoot.ico");
        res.set_manifest_file("packaging/windows/myshoot.manifest");
        res.set("ProductName", "MyShoot");
        res.set("FileDescription", "MyShoot screenshot tool");
        res.set("CompanyName", "Harith Dilshan");
        res.set("LegalCopyright", "Copyright 2026 Harith Dilshan. GPL-3.0.");
        res.set("OriginalFilename", "MyShoot.exe");
        res.compile().expect("Windows resources");
    }
}
