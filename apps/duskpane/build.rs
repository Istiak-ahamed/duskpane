fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=duskpane.exe.manifest");
        println!("cargo:rerun-if-changed=../../assets/icon/duskpane.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("duskpane.exe.manifest");

        let icon_path = std::path::Path::new("../../assets/icon/duskpane.ico");
        if icon_path.exists() {
            res.set_icon("../../assets/icon/duskpane.ico");
        }

        res.set("ProductName", "Duskpane");
        res.set(
            "FileDescription",
            "Calm, HDR-safe Windows 11 eye-care utility",
        );
        res.set("CompanyName", "Istiak Ahamed");
        res.set(
            "LegalCopyright",
            "Copyright (C) 2026 Istiak Ahamed (GPL-3.0)",
        );
        res.set("OriginalFilename", "duskpane.exe");
        res.set("InternalName", "duskpane");

        if let Err(err) = res.compile() {
            panic!("failed to compile Windows resource metadata: {err}");
        }
    }
}
