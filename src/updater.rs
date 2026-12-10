use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

pub const GITHUB_REPO: &str = "sirdmitrii/vellum";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub is_installer: bool,
}

#[derive(Debug, Clone)]
pub enum PreparedUpdate {
    Installer { installer_path: PathBuf, install_dir: PathBuf },
    StandaloneExe { exe_path: PathBuf },
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Removes leftover files from previous updates.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_exe_path(&exe);
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }
    let temp_installer = std::env::temp_dir().join("vellum-update-setup.exe");
    if temp_installer.exists() {
        let _ = fs::remove_file(temp_installer);
    }
}

fn old_exe_path(exe: &Path) -> PathBuf {
    let name = exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vellum.exe");
    exe.with_file_name(format!("{name}.old"))
}

fn new_exe_path(exe: &Path) -> PathBuf {
    let name = exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("vellum.exe");
    exe.with_file_name(format!("{name}.new"))
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let main_part = cleaned.split('-').next()?;
    let mut parts = main_part.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

/// Checks GitHub Releases API for a newer version of Vellum.
pub fn check_for_update_blocking() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(10))
        .build();

    let resp = agent
        .get(&url)
        .set("User-Agent", &format!("vellum/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Ошибка проверки обновлений: {e}"))?;

    let release: GithubRelease = resp
        .into_json()
        .map_err(|e| format!("Ошибка разбора ответа GitHub: {e}"))?;

    if !is_newer_version(&release.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    // Prefer the Windows installer asset (`Vellum-Setup-x64.exe`), fall back to standalone `.exe`.
    let installer_asset = release.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.ends_with(".exe") && lower.contains("setup")
    });

    let (asset, is_installer) = if let Some(a) = installer_asset {
        (a, true)
    } else if let Some(a) = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
    {
        (a, false)
    } else {
        return Ok(None);
    };

    let version = release
        .tag_name
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    Ok(Some(UpdateInfo {
        version,
        download_url: asset.browser_download_url.clone(),
        is_installer,
    }))
}

fn download_pe_file(url: &str, dest: &Path) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(180))
        .build();

    let resp = agent
        .get(url)
        .set("User-Agent", &format!("vellum/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("Не удалось скачать обновление: {e}"))?;

    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest)
        .map_err(|e| format!("Не удалось создать временный файл обновления: {e}"))?;

    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    let mut header = [0u8; 2];
    let mut header_filled = 0usize;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка загрузки обновления: {e}"))?;
        if n == 0 {
            break;
        }
        if header_filled < 2 {
            let take = (2 - header_filled).min(n);
            header[header_filled..header_filled + take].copy_from_slice(&buf[..take]);
            header_filled += take;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи обновления: {e}"))?;
        total += n as u64;
    }
    file.sync_all().ok();
    drop(file);

    if total < 1024 * 1024 || header != *b"MZ" {
        let _ = fs::remove_file(dest);
        return Err("Скачанный файл повреждён или не является исполняемым".to_string());
    }

    Ok(())
}

/// Downloads the update in the background and prepares it for instant restart.
pub fn download_and_prepare_update_blocking(info: &UpdateInfo) -> Result<PreparedUpdate, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь exe: {e}"))?;

    if info.is_installer {
        let installer_path = std::env::temp_dir().join("vellum-update-setup.exe");
        download_pe_file(&info.download_url, &installer_path)?;
        let install_dir = current_exe
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        Ok(PreparedUpdate::Installer {
            installer_path,
            install_dir,
        })
    } else {
        let new_path = new_exe_path(&current_exe);
        let old_path = old_exe_path(&current_exe);
        download_pe_file(&info.download_url, &new_path)?;

        if old_path.exists() {
            let _ = fs::remove_file(&old_path);
        }

        fs::rename(&current_exe, &old_path)
            .map_err(|e| format!("Не удалось заменить текущий файл: {e}"))?;

        if let Err(err) = fs::rename(&new_path, &current_exe) {
            let _ = fs::rename(&old_path, &current_exe);
            let _ = fs::remove_file(&new_path);
            return Err(format!("Не удалось применить обновление: {err}"));
        }

        Ok(PreparedUpdate::StandaloneExe {
            exe_path: current_exe,
        })
    }
}

/// Launches the prepared update (silent installer or swapped exe) right before exit.
pub fn apply_prepared_update(prepared: &PreparedUpdate) -> Result<(), String> {
    match prepared {
        PreparedUpdate::Installer {
            installer_path,
            install_dir,
        } => {
            let dir_arg = format!("/DIR={}", install_dir.display());
            std::process::Command::new(installer_path)
                .args([
                    "/VERYSILENT",
                    "/SUPPRESSMSGBOXES",
                    "/NORESTART",
                    "/CLOSEAPPLICATIONS",
                    "/SP-",
                    &dir_arg,
                ])
                .spawn()
                .map_err(|e| format!("Не удалось запустить установщик обновления: {e}"))?;
            Ok(())
        }
        PreparedUpdate::StandaloneExe { exe_path } => {
            std::process::Command::new(exe_path)
                .spawn()
                .map_err(|e| format!("Не удалось перезапустить Vellum: {e}"))?;
            Ok(())
        }
    }
}
