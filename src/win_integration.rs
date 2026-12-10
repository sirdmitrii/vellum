#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// File extensions registered for Vellum in Windows "Default apps" and "Open with".
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    ".txt", ".log", ".md", ".markdown", ".json", ".toml", ".yaml", ".yml", ".ini", ".cfg",
    ".conf", ".xml", ".csv", ".rs", ".py", ".js", ".ts", ".tsx", ".html", ".css", ".sql", ".sh",
    ".ps1", ".c", ".cpp", ".h", ".go",
];

#[cfg(windows)]
const PROG_ID: &str = "Vellum.TextFile";

/// Registers the current `vellum.exe` in HKCU as a Windows Default App
/// (no administrator privileges required) and opens Windows Settings -> Default apps -> Vellum.
#[cfg(windows)]
pub fn register_and_open_default_apps() -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к vellum.exe: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();
    let icon_value = format!("\"{exe_str}\",0");
    let open_cmd = format!("\"{exe_str}\" \"%1\"");

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. ProgID: HKCU\Software\Classes\Vellum.TextFile
    let (prog_key, _) = hkcu
        .create_subkey(format!("Software\\Classes\\{PROG_ID}"))
        .map_err(|e| format!("Ошибка записи ProgID: {e}"))?;
    prog_key
        .set_value("", &"Текстовый документ (Vellum)")
        .map_err(|e| format!("Ошибка записи описания: {e}"))?;

    let (icon_key, _) = prog_key
        .create_subkey("DefaultIcon")
        .map_err(|e| format!("Ошибка записи иконки: {e}"))?;
    icon_key
        .set_value("", &icon_value)
        .map_err(|e| format!("Ошибка записи пути иконки: {e}"))?;

    let (cmd_key, _) = prog_key
        .create_subkey("shell\\open\\command")
        .map_err(|e| format!("Ошибка записи команды запуска: {e}"))?;
    cmd_key
        .set_value("", &open_cmd)
        .map_err(|e| format!("Ошибка записи команды: {e}"))?;

    // 2. Applications\vellum.exe (for "Open with" menu)
    let (app_key, _) = hkcu
        .create_subkey("Software\\Classes\\Applications\\vellum.exe")
        .map_err(|e| format!("Ошибка записи Applications: {e}"))?;
    app_key.set_value("FriendlyAppName", &"Vellum").ok();

    if let Ok((app_icon, _)) = app_key.create_subkey("DefaultIcon") {
        app_icon.set_value("", &icon_value).ok();
    }
    if let Ok((app_cmd, _)) = app_key.create_subkey("shell\\open\\command") {
        app_cmd.set_value("", &open_cmd).ok();
    }
    if let Ok((supported, _)) = app_key.create_subkey("SupportedTypes") {
        for ext in SUPPORTED_EXTENSIONS {
            supported.set_value(ext, &"").ok();
        }
    }

    // 3. Capabilities & RegisteredApplications (for Windows Settings -> Default apps)
    let (cap_key, _) = hkcu
        .create_subkey("Software\\Vellum\\Capabilities")
        .map_err(|e| format!("Ошибка записи Capabilities: {e}"))?;
    cap_key.set_value("ApplicationName", &"Vellum").ok();
    cap_key
        .set_value(
            "ApplicationDescription",
            &"Быстрый и лёгкий блокнот для Windows",
        )
        .ok();

    let (assoc_key, _) = cap_key
        .create_subkey("FileAssociations")
        .map_err(|e| format!("Ошибка записи FileAssociations: {e}"))?;
    for ext in SUPPORTED_EXTENSIONS {
        assoc_key.set_value(ext, &PROG_ID).ok();

        // Also register OpenWithProgids so Windows lists Vellum immediately in "Open with"
        if let Ok((owp_key, _)) =
            hkcu.create_subkey(format!("Software\\Classes\\{ext}\\OpenWithProgids"))
        {
            owp_key.set_value(PROG_ID, &"").ok();
        }
    }

    let (reg_apps, _) = hkcu
        .create_subkey("Software\\RegisteredApplications")
        .map_err(|e| format!("Ошибка записи RegisteredApplications: {e}"))?;
    reg_apps
        .set_value("Vellum", &"Software\\Vellum\\Capabilities")
        .map_err(|e| format!("Ошибка регистрации Vellum: {e}"))?;

    // 4. Open Windows 10/11 Default Apps settings directly on Vellum
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("cmd")
        .args([
            "/C",
            "start",
            "",
            "ms-settings:defaultapps?registeredAppUser=Vellum",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();

    Ok(())
}

#[cfg(not(windows))]
pub fn register_and_open_default_apps() -> Result<(), String> {
    Ok(())
}
