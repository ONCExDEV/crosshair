fn main() {
    println!("cargo:rerun-if-changed=res/icon.ico");
    println!("cargo:rerun-if-changed=res/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Complete version info and a manifest. Unsigned programs without
        // them look a lot more like malware to antivirus heuristics.
        let mut res = winresource::WindowsResource::new();
        res.set_icon("res/icon.ico");
        res.set_manifest_file("res/app.manifest");
        res.set("ProductName", "Pinpoint");
        res.set("FileDescription", "Pinpoint crosshair overlay");
        res.set("CompanyName", "ONCExDEV");
        res.set("InternalName", "pinpoint");
        res.set("OriginalFilename", "Pinpoint.exe");
        res.set("LegalCopyright", "Copyright 2026 ONCExDEV. Licensed under Apache 2.0.");
        res.set("Comments", "Open source: https://github.com/ONCExDEV/crosshair");
        res.compile().expect("failed to embed Windows resources");
    }
}
