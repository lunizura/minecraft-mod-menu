//! Pure-Rust self-contained one-click Windows installer & uninstaller.
//! Installs `Minecraft_Mod_Menu.exe` and `mc-cli.exe` to `%LOCALAPPDATA%\MinecraftModMenu`
//! without requiring admin rights, configures User PATH, creates Start Menu & Desktop
//! shortcuts, and registers an Add/Remove Programs uninstaller.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flate2::read::GzDecoder;

const APP_NAME: &str = "Minecraft Mod Menu";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLISHER: &str = "lunizura";
const INSTALL_DIR_NAME: &str = "MinecraftModMenu";
const GUI_EXE: &str = "Minecraft_Mod_Menu.exe";
const CLI_EXE: &str = "mc-cli.exe";
const UNINSTALL_EXE: &str = "uninstall.exe";
const ICON_FILE: &str = "icon.ico";

#[cfg(feature = "bundled-payload")]
const GUI_PAYLOAD_GZ: &[u8] = include_bytes!("../payload/Minecraft_Mod_Menu.exe.gz");
#[cfg(not(feature = "bundled-payload"))]
const GUI_PAYLOAD_GZ: &[u8] = &[];

#[cfg(feature = "bundled-payload")]
const CLI_PAYLOAD_GZ: &[u8] = include_bytes!("../payload/mc-cli.exe.gz");
#[cfg(not(feature = "bundled-payload"))]
const CLI_PAYLOAD_GZ: &[u8] = &[];

const ICON_BYTES: &[u8] = include_bytes!("../../../assets/icon.ico");

#[derive(Debug, Default)]
struct Options {
    silent: bool,
    no_desktop: bool,
    no_registry: bool,
    uninstall: bool,
    custom_dir: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--silent" | "/S" | "-s" => opts.silent = true,
            "--no-desktop" => opts.no_desktop = true,
            "--no-registry" => opts.no_registry = true,
            "--uninstall" => opts.uninstall = true,
            "--dir" => {
                i += 1;
                let dir = args
                    .get(i)
                    .ok_or_else(|| "Missing path after --dir".to_string())?;
                opts.custom_dir = Some(PathBuf::from(dir));
            }
            "--help" | "-h" => {
                return Err(format!(
                    "{APP_NAME} Setup v{APP_VERSION}\n\nFlags:\n  --silent        Install headlessly\n  --no-desktop    Skip Desktop shortcut\n  --no-registry   Skip PATH, shortcuts, and Add/Remove Programs\n  --dir <PATH>    Custom install directory\n  --uninstall     Remove installed application"
                ));
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(opts)
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join(INSTALL_DIR_NAME)
    } else if let Some(home) = std::env::var_os("USERPROFILE") {
        PathBuf::from(home)
            .join("AppData")
            .join("Local")
            .join(INSTALL_DIR_NAME)
    } else {
        PathBuf::from(INSTALL_DIR_NAME)
    }
}

/// Extract a gzip-compressed byte slice to `dest`. If the slice is empty (e.g. non-bundled test),
/// writes an empty placeholder file.
pub fn extract_gz(gz_bytes: &[u8], dest: &Path) -> Result<u64, String> {
    if gz_bytes.is_empty() {
        fs::write(dest, []).map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
        return Ok(0);
    }
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut buf = Vec::new();
    decoder
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed decompressing payload for {}: {e}", dest.display()))?;
    fs::write(dest, &buf).map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
    Ok(buf.len() as u64)
}

/// Case-insensitively add `entry` to a `;`-separated Windows PATH string without duplicates.
pub fn add_path_entry(current: &str, entry: &str) -> (String, bool) {
    let target = entry.trim_end_matches(['\\', '/']);
    let mut parts: Vec<String> = current
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    if parts
        .iter()
        .any(|p| p.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(target))
    {
        return (parts.join(";"), false);
    }
    parts.push(target.to_string());
    (parts.join(";"), true)
}

/// Case-insensitively remove `entry` from a `;`-separated Windows PATH string.
pub fn remove_path_entry(current: &str, entry: &str) -> (String, bool) {
    let target = entry.trim_end_matches(['\\', '/']);
    let original: Vec<&str> = current
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let filtered: Vec<&str> = original
        .iter()
        .copied()
        .filter(|p| !p.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(target))
        .collect();
    let changed = filtered.len() != original.len();
    (filtered.join(";"), changed)
}

fn do_install(opts: &Options) -> Result<PathBuf, String> {
    let install_dir = opts.custom_dir.clone().unwrap_or_else(default_install_dir);
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create {}: {e}", install_dir.display()))?;

    let gui_size = extract_gz(GUI_PAYLOAD_GZ, &install_dir.join(GUI_EXE))?;
    let cli_size = extract_gz(CLI_PAYLOAD_GZ, &install_dir.join(CLI_EXE))?;
    fs::write(install_dir.join(ICON_FILE), ICON_BYTES)
        .map_err(|e| format!("Failed writing icon: {e}"))?;

    // Copy self as uninstall.exe so Add/Remove Programs can invoke it
    if let Ok(self_exe) = std::env::current_exe() {
        let target_uninst = install_dir.join(UNINSTALL_EXE);
        if self_exe != target_uninst {
            let _ = fs::copy(&self_exe, &target_uninst);
        }
    }

    let total_kb = ((gui_size + cli_size + ICON_BYTES.len() as u64) / 1024) as u32;

    if !opts.no_registry {
        #[cfg(windows)]
        win_platform::register_install(&install_dir, total_kb, !opts.no_desktop)?;
    }

    let _ = total_kb;
    Ok(install_dir)
}

fn do_uninstall(opts: &Options) -> Result<(), String> {
    let install_dir = opts.custom_dir.clone().unwrap_or_else(default_install_dir);

    if !opts.no_registry {
        #[cfg(windows)]
        win_platform::unregister_install(&install_dir);
    }

    for fname in [GUI_EXE, CLI_EXE, ICON_FILE] {
        let p = install_dir.join(fname);
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
    }

    #[cfg(windows)]
    {
        if install_dir.exists() {
            win_platform::schedule_self_delete(&install_dir);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = fs::remove_dir_all(&install_dir);
    }

    Ok(())
}

#[cfg(windows)]
mod win_platform {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, SendMessageTimeoutW, HWND_BROADCAST, IDYES, MB_ICONERROR, MB_ICONINFORMATION,
        MB_OK, MB_YESNO, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::{RegKey, RegValue};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const UNINSTALL_SUBKEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MinecraftModMenu";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn ask_yes_no(title: &str, body: &str) -> bool {
        let t = to_wide(title);
        let b = to_wide(body);
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                b.as_ptr(),
                t.as_ptr(),
                MB_YESNO | MB_ICONINFORMATION,
            ) == IDYES
        }
    }

    pub fn show_info(title: &str, body: &str) {
        let t = to_wide(title);
        let b = to_wide(body);
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                b.as_ptr(),
                t.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }

    pub fn show_error(title: &str, body: &str) {
        let t = to_wide(title);
        let b = to_wide(body);
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                b.as_ptr(),
                t.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    fn broadcast_env_change() {
        let env_name = to_wide("Environment");
        let mut _result: usize = 0;
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                env_name.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                1000,
                &mut _result,
            );
        }
    }

    fn update_user_path(install_dir: &Path, add: bool) {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(env_key) = hkcu.open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE) else {
            return;
        };
        let current = env_key.get_value::<String, _>("Path").unwrap_or_default();
        let dir_str = install_dir.to_string_lossy();
        let (updated, changed) = if add {
            add_path_entry(&current, &dir_str)
        } else {
            remove_path_entry(&current, &dir_str)
        };
        if changed {
            // Preserve REG_EXPAND_SZ so %USERPROFILE% / %LOCALAPPDATA% entries keep working
            let mut bytes = Vec::with_capacity((updated.len() + 1) * 2);
            for unit in updated.encode_utf16().chain(std::iter::once(0)) {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            let val = RegValue {
                vtype: winreg::enums::RegType::REG_EXPAND_SZ,
                bytes,
            };
            let _ = env_key.set_raw_value("Path", &val);
            broadcast_env_change();
        }
    }

    fn shortcut_paths() -> (Option<PathBuf>, Option<PathBuf>) {
        let start_menu = std::env::var_os("APPDATA").map(|ad| {
            PathBuf::from(ad)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(format!("{APP_NAME}.lnk"))
        });
        let desktop = std::env::var_os("USERPROFILE").map(|up| {
            PathBuf::from(up)
                .join("Desktop")
                .join(format!("{APP_NAME}.lnk"))
        });
        (start_menu, desktop)
    }

    fn create_shortcut(lnk_path: &Path, target: &Path, work_dir: &Path, icon: &Path) {
        let script = r#"
$sh = New-Object -ComObject WScript.Shell
$sc = $sh.CreateShortcut($env:MC_LNK_PATH)
$sc.TargetPath = $env:MC_LNK_TARGET
$sc.WorkingDirectory = $env:MC_LNK_WORKDIR
$sc.IconLocation = $env:MC_LNK_ICON + ",0"
$sc.Description = "Minecraft Mod Menu & World Editor"
$sc.Save()
"#;
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("MC_LNK_PATH", lnk_path)
            .env("MC_LNK_TARGET", target)
            .env("MC_LNK_WORKDIR", work_dir)
            .env("MC_LNK_ICON", icon)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    pub fn register_install(
        install_dir: &Path,
        size_kb: u32,
        create_desktop: bool,
    ) -> Result<(), String> {
        update_user_path(install_dir, true);

        let gui_exe = install_dir.join(GUI_EXE);
        let icon = install_dir.join(ICON_FILE);
        let (start_menu, desktop) = shortcut_paths();
        if let Some(sm) = start_menu {
            if let Some(parent) = sm.parent() {
                let _ = fs::create_dir_all(parent);
            }
            create_shortcut(&sm, &gui_exe, install_dir, &icon);
        }
        if create_desktop {
            if let Some(dk) = desktop {
                create_shortcut(&dk, &gui_exe, install_dir, &icon);
            }
        }

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (uninst_key, _) = hkcu
            .create_subkey(UNINSTALL_SUBKEY)
            .map_err(|e| format!("Registry error: {e}"))?;
        let uninst_cmd = format!(
            "\"{}\" --uninstall",
            install_dir.join(UNINSTALL_EXE).display()
        );
        let _ = uninst_key.set_value("DisplayName", &APP_NAME);
        let _ = uninst_key.set_value("DisplayVersion", &APP_VERSION);
        let _ = uninst_key.set_value("Publisher", &PUBLISHER);
        let _ = uninst_key.set_value("InstallLocation", &install_dir.to_string_lossy().as_ref());
        let _ = uninst_key.set_value("DisplayIcon", &format!("{},0", icon.display()));
        let _ = uninst_key.set_value("UninstallString", &uninst_cmd);
        let _ = uninst_key.set_value("NoModify", &1u32);
        let _ = uninst_key.set_value("NoRepair", &1u32);
        let _ = uninst_key.set_value("EstimatedSize", &size_kb);
        Ok(())
    }

    pub fn unregister_install(install_dir: &Path) {
        update_user_path(install_dir, false);
        let (start_menu, desktop) = shortcut_paths();
        if let Some(sm) = start_menu {
            let _ = fs::remove_file(sm);
        }
        if let Some(dk) = desktop {
            let _ = fs::remove_file(dk);
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(UNINSTALL_SUBKEY);
    }

    pub fn launch_app(install_dir: &Path) {
        let _ = Command::new(install_dir.join(GUI_EXE))
            .current_dir(install_dir)
            .spawn();
    }

    pub fn schedule_self_delete(install_dir: &Path) {
        let dir_str = install_dir.to_string_lossy();
        let cmd_str = format!("ping 127.0.0.1 -n 2 >nul & rmdir /s /q \"{dir_str}\"");
        let _ = Command::new("cmd")
            .args(["/c", &cmd_str])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_args(&raw_args) {
        Ok(o) => o,
        Err(msg) => {
            #[cfg(windows)]
            win_platform::show_info(&format!("{APP_NAME} Setup"), &msg);
            #[cfg(not(windows))]
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };

    if opts.uninstall {
        #[cfg(windows)]
        if !opts.silent
            && !win_platform::ask_yes_no(
                &format!("Uninstall {APP_NAME}"),
                &format!("Remove {APP_NAME} v{APP_VERSION} and its shortcuts from this PC?\n(Your Minecraft worlds and backups will NOT be touched.)"),
            )
        {
            return ExitCode::SUCCESS;
        }

        return match do_uninstall(&opts) {
            Ok(()) => {
                #[cfg(windows)]
                if !opts.silent {
                    win_platform::show_info(
                        &format!("{APP_NAME} Uninstalled"),
                        &format!("{APP_NAME} has been removed.\nYour Minecraft worlds and backups are untouched."),
                    );
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                #[cfg(windows)]
                if !opts.silent {
                    win_platform::show_error("Uninstall Failed", &e);
                }
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }

    let target_dir = opts.custom_dir.clone().unwrap_or_else(default_install_dir);

    #[cfg(windows)]
    if !opts.silent
        && !win_platform::ask_yes_no(
            &format!("{APP_NAME} v{APP_VERSION} Setup"),
            &format!(
                "Install {APP_NAME} v{APP_VERSION}?\n\nLocation: {}\n\n• Lightweight native GUI + mc-cli added to PATH\n• Start Menu & Desktop shortcuts\n• Add/Remove Programs uninstaller\n• No admin rights required",
                target_dir.display()
            ),
        )
    {
        return ExitCode::SUCCESS;
    }

    match do_install(&opts) {
        Ok(installed_dir) => {
            #[cfg(windows)]
            if !opts.silent
                && win_platform::ask_yes_no(
                    &format!("{APP_NAME} Installed"),
                    &format!(
                        "{APP_NAME} v{APP_VERSION} installed to:\n{}\n\nLaunch {APP_NAME} now?",
                        installed_dir.display()
                    ),
                )
            {
                win_platform::launch_app(&installed_dir);
            }
            let _ = installed_dir;
            ExitCode::SUCCESS
        }
        Err(e) => {
            #[cfg(windows)]
            if !opts.silent {
                win_platform::show_error("Install Failed", &e);
            }
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_extract_gz_roundtrip() {
        let dir = TempDir::new().unwrap();
        let out = dir.path().join("hello.bin");

        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(b"minecraft mod menu rust payload").unwrap();
        let compressed = enc.finish().unwrap();

        let written = extract_gz(&compressed, &out).unwrap();
        assert_eq!(written, 31);
        assert_eq!(fs::read(&out).unwrap(), b"minecraft mod menu rust payload");
    }

    #[test]
    fn test_path_add_dedupe_remove() {
        let base = r"C:\Windows\System32;C:\Users\dev\.cargo\bin";
        let (added, changed) = add_path_entry(base, r"C:\Users\dev\AppData\Local\MinecraftModMenu");
        assert!(changed);
        assert!(added.ends_with(r"MinecraftModMenu"));

        let (deduped, changed2) =
            add_path_entry(&added, r"c:\users\dev\appdata\local\minecraftmodmenu\");
        assert!(!changed2);
        assert_eq!(deduped, added);

        let (removed, changed3) =
            remove_path_entry(&added, r"C:\Users\dev\AppData\Local\MinecraftModMenu");
        assert!(changed3);
        assert_eq!(removed, base);
    }

    #[test]
    fn test_parse_args() {
        let args: Vec<String> = [
            "--silent",
            "--no-desktop",
            "--no-registry",
            "--dir",
            r"C:\Temp\MC",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let opts = parse_args(&args).unwrap();
        assert!(opts.silent);
        assert!(opts.no_desktop);
        assert!(opts.no_registry);
        assert_eq!(opts.custom_dir, Some(PathBuf::from(r"C:\Temp\MC")));
    }
}
