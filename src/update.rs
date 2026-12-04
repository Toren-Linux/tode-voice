use reqwest::blocking::Client;
use serde_json::Value;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const REPO: &str = "Toren-Linux/tode-voice";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn normalize_version(tag: &str) -> (u64, u64, u64) {
    let clean = tag.trim().trim_start_matches('v');
    let mut parts = clean.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn is_newer(latest_tag: &str, current: &str) -> bool {
    normalize_version(latest_tag) > normalize_version(current)
}

pub fn run_update(check_only: bool) -> Result<(), String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(format!("tode-voice/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("Failed to check releases: {e}"))?;

    if resp.status().as_u16() == 404 {
        println!("No published GitHub releases found yet for {REPO}.");
        println!("Current version: v{CURRENT_VERSION}");
        return Ok(());
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub API HTTP {}", resp.status().as_u16()));
    }

    let release: Value = resp
        .json()
        .map_err(|e| format!("Invalid JSON from GitHub: {e}"))?;
    let tag = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Release missing tag_name".to_string())?;

    if !is_newer(tag, CURRENT_VERSION) {
        println!("tode-voice is up to date (v{CURRENT_VERSION}).");
        return Ok(());
    }

    println!("Update available: v{CURRENT_VERSION} -> {tag}");
    if check_only {
        println!("Run `tode-voice update` to install it.");
        return Ok(());
    }

    let asset_url = release
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|item| {
                let name = item.get("name")?.as_str()?;
                if name.ends_with("linux-x86_64.tar.gz") {
                    item.get("browser_download_url")?.as_str().map(String::from)
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| format!("No linux-x86_64.tar.gz asset found in release {tag}."))?;

    let tmp_dir = env::temp_dir().join(format!("tode-voice-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;

    let archive_path = tmp_dir.join("tode-voice.tar.gz");
    let bytes = client
        .get(&asset_url)
        .send()
        .map_err(|e| format!("Failed to download release: {e}"))?
        .bytes()
        .map_err(|e| format!("Failed to read release bytes: {e}"))?;
    fs::write(&archive_path, &bytes).map_err(|e| format!("Failed to write archive: {e}"))?;

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&tmp_dir)
        .status()
        .map_err(|e| format!("Failed to run tar: {e}"))?;
    if !status.success() {
        return Err(format!("tar extraction failed ({status})"));
    }

    let new_bin = tmp_dir.join("tode-voice").join("tode-voice");
    if !new_bin.exists() {
        return Err("Extracted archive did not contain tode-voice binary.".to_string());
    }

    let target_bin: PathBuf = env::current_exe().unwrap_or_else(|_| {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        home.join(".local/bin/tode-voice")
    });

    let staged = target_bin.with_extension("new");
    fs::copy(&new_bin, &staged).map_err(|e| format!("Failed to stage binary: {e}"))?;
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Failed to set permissions: {e}"))?;
    fs::rename(&staged, &target_bin)
        .map_err(|e| format!("Failed to replace {}: {e}", target_bin.display()))?;

    let _ = fs::remove_dir_all(&tmp_dir);
    println!("Updated {} to {tag}!", target_bin.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
    }
}
