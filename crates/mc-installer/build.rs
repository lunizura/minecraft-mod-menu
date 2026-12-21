fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "Minecraft Mod Menu Setup");
        res.set(
            "FileDescription",
            "One-Click Installer for Minecraft Mod Menu",
        );
        res.set("CompanyName", "lunizura");
        res.set("LegalCopyright", "MIT License");

        // Locate Windows SDK rc.exe if it isn't on PATH
        if let Some(rc_dir) = find_windows_sdk_bin() {
            res.set_toolkit_path(&rc_dir);
        }

        if let Err(err) = res.compile() {
            println!("cargo:warning=Skipping Windows resource embedding: {err}");
        }
    }
}

#[cfg(windows)]
fn find_windows_sdk_bin() -> Option<String> {
    let kits_bin = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<_> = entries
        .flatten()
        .map(|e| e.path().join("x64"))
        .filter(|p| p.join("rc.exe").is_file())
        .collect();
    versions.sort();
    versions.pop().map(|p| p.to_string_lossy().to_string())
}
