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

/// Removes leftover `vellum.exe.old` from a previous in-place update.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_exe_path(&exe);
        if old.exists() {
            let _ = fs::remove_file(old);
        }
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
/// Runs off the UI thread.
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

    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("vellum.exe"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });

    let Some(asset) = asset else {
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
    }))
}

/// Downloads the new binary in the background and swaps it in-place on Windows.
/// Windows allows renaming a running `.exe`, so the swap is atomic and safe.
pub fn download_and_install_update_blocking(info: &UpdateInfo) -> Result<PathBuf, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь exe: {e}"))?;
    let new_path = new_exe_path(&current_exe);
    let old_path = old_exe_path(&current_exe);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(120))
        .build();

    let resp = agent
        .get(&info.download_url)
        .set("User-Agent", &format!("vellum/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("Не удалось скачать обновление: {e}"))?;

    let mut reader = resp.into_reader();
    let mut file = fs::File::create(&new_path)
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

    // Basic sanity check: valid Windows PE header ("MZ") and reasonable size.
    if total < 1024 * 1024 || header != *b"MZ" {
        let _ = fs::remove_file(&new_path);
        return Err("Скачанный файл повреждён или не является исполняемым".to_string());
    }

    if old_path.exists() {
        let _ = fs::remove_file(&old_path);
    }

    fs::rename(&current_exe, &old_path)
        .map_err(|e| format!("Не удалось заменить текущий файл: {e}"))?;

    if let Err(err) = fs::rename(&new_path, &current_exe) {
        // Roll back if final rename failed.
        let _ = fs::rename(&old_path, &current_exe);
        let _ = fs::remove_file(&new_path);
        return Err(format!("Не удалось применить обновление: {err}"));
    }

    Ok(current_exe)
}

pub fn restart_into_new_binary(exe_path: &Path) -> Result<(), String> {
    std::process::Command::new(exe_path)
        .spawn()
        .map_err(|e| format!("Не удалось перезапустить Vellum: {e}"))?;
    Ok(())
}
