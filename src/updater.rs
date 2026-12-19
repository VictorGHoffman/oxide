//! Looks for a newer Oxide in the GitHub releases and installs it.
//!
//! Each release carries `Oxide.exe` (Windows) and `Oxide-<version>-x86_64.AppImage`
//! (Linux). The running program is replaced on disk; the new version starts
//! when Oxide is restarted.

use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;

const LATEST: &str = "https://api.github.com/repos/VictorGHoffman/oxide/releases/latest";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// A newer version than the one running.
#[derive(Debug, Clone)]
pub struct Release {
    /// Without the leading `v` (e.g. `1.2.0`).
    pub version: String,
    /// The file to download for this system; `None` when it cannot be installed
    /// from here (no file for this system, or a development build).
    pub download: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// The file that gets replaced by an update.
enum Target {
    /// The running executable (Windows).
    #[cfg_attr(not(windows), allow(dead_code))]
    Exe(PathBuf),
    /// The `.AppImage` file the program was started from (Linux).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    AppImage(PathBuf),
}

fn target() -> Option<Target> {
    // A development build must not overwrite itself with a release.
    if cfg!(debug_assertions) {
        return None;
    }
    system_target()
}

#[cfg(windows)]
fn system_target() -> Option<Target> {
    std::env::current_exe().ok().map(Target::Exe)
}

#[cfg(target_os = "linux")]
fn system_target() -> Option<Target> {
    std::env::var_os("APPIMAGE").map(|p| Target::AppImage(PathBuf::from(p)))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn system_target() -> Option<Target> {
    None
}

/// Whether a release file is the one for this system.
fn is_asset_for(target: &Target, name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    match target {
        Target::Exe(_) => name.ends_with(".exe"),
        Target::AppImage(_) => name.ends_with(".appimage"),
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Oxide/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())
}

/// `true` when `candidate` (e.g. `1.10.0`) is a later version than `current`.
fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        let version = version.trim().trim_start_matches('v');
        let version = version.split(['-', '+']).next().unwrap_or("");
        version.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    }
    let (mut a, mut b) = (parts(candidate), parts(current));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// The latest release, when it is newer than the running version.
pub async fn check() -> Result<Option<Release>, String> {
    let response = client()?
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("GitHub answered {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    let release: GhRelease = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;

    let version = release.tag_name.trim_start_matches('v').to_string();
    if !is_newer(&version, CURRENT) {
        return Ok(None);
    }
    let download = target().and_then(|target| {
        release
            .assets
            .iter()
            .find(|a| is_asset_for(&target, &a.name))
            .map(|a| a.browser_download_url.clone())
    });
    Ok(Some(Release { version, download }))
}

/// Downloads `url` and puts it in place of the running program.
pub async fn install(url: String) -> Result<(), String> {
    let target = target().ok_or("This copy of Oxide cannot update itself.")?;
    let response = client()?
        .get(&url)
        .timeout(Duration::from_secs(600))
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Download failed: the server answered {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|e| format!("Download failed: {e}"))?;

    match target {
        Target::Exe(path) => {
            if !bytes.starts_with(b"MZ") {
                return Err("The downloaded file is not a Windows program.".into());
            }
            let temp = path.with_extension("update.tmp");
            std::fs::write(&temp, &bytes).map_err(|e| format!("Could not write the update: {e}"))?;
            let result = self_replace::self_replace(&temp);
            let _ = std::fs::remove_file(&temp);
            result.map_err(|e| format!("Could not replace Oxide: {e}"))
        }
        Target::AppImage(path) => {
            if !bytes.starts_with(b"\x7fELF") {
                return Err("The downloaded file is not an AppImage.".into());
            }
            let mut temp = path.clone().into_os_string();
            temp.push(".new");
            let temp = PathBuf::from(temp);
            std::fs::write(&temp, &bytes).map_err(|e| format!("Could not write the update: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755));
            }
            std::fs::rename(&temp, &path).map_err(|e| {
                let _ = std::fs::remove_file(&temp);
                format!("Could not replace Oxide: {e}")
            })
        }
    }
}

/// Starts the (updated) program again; the caller then closes this one.
pub fn relaunch() -> Result<(), String> {
    let path = match target() {
        Some(Target::Exe(path) | Target::AppImage(path)) => path,
        None => std::env::current_exe().map_err(|e| e.to_string())?,
    };
    std::process::Command::new(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not restart Oxide: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("1.2.0", "1.1.1"));
        assert!(is_newer("v1.10.0", "1.9.9"));
        assert!(is_newer("2", "1.9"));
        assert!(!is_newer("1.1.1", "1.1.1"));
        assert!(!is_newer("1.1.0", "1.1.1"));
        assert!(!is_newer("1.1", "1.1.0"));
    }
}
