//! Looks for a newer release on GitHub and, on Windows, downloads its installer.
//! Nothing is installed unless the person asks for it. The only thing sent is the request itself.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/RogueAssassin/Linewright/releases/latest";
/// Downloads are only taken from this project's own releases.
const DOWNLOADS: &str = "https://github.com/RogueAssassin/Linewright/releases/download/";
const PAGE: &str = "https://github.com/RogueAssassin/Linewright/releases/latest";
const AGENT: &str = concat!("Linewright/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Installer {
    pub name: String,
    url: String,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    /// Where to read about it, or to download it by hand.
    pub page: String,
    /// Set only where the update can be installed from inside the editor.
    pub installer: Option<Installer>,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let v = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(v)
}

/// The release described by GitHub's answer, if it is newer than `current`.
fn newer(json: &Value, current: &str) -> Option<Release> {
    let version = json["tag_name"].as_str()?.trim_start_matches('v');
    if numbers(version)? <= numbers(current)? {
        return None;
    }
    let wanted = format!("linewright_{version}_x64-setup.exe");
    let installer = json["assets"].as_array().into_iter().flatten().find_map(|a| {
        let name = a["name"].as_str().filter(|n| *n == wanted)?;
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS))?;
        let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?;
        Some(Installer { name: name.into(), url: url.into(), sha256: sha256.to_ascii_lowercase() })
    });
    let can_install = cfg!(all(windows, target_arch = "x86_64"));
    Some(Release { version: version.into(), page: PAGE.into(), installer: installer.filter(|_| can_install) })
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // the system's own TLS and certificates, so company proxies' certificates are trusted
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().tls_config(tls).user_agent(AGENT).timeout_global(Some(Duration::from_secs(300))).build().new_agent()
}

/// Asks GitHub for the latest release. `None` means this is already up to date.
pub fn check(current: &str) -> Result<Option<Release>, String> {
    let json: Value = agent()
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut r| r.body_mut().read_json())
        .map_err(|e| format!("Couldn't check for updates: {e}"))?;
    Ok(newer(&json, current))
}

fn matches(bytes: &[u8], sha256: &str) -> bool {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>() == sha256
}

/// Downloads the installer and keeps it only if it is the file GitHub listed.
pub fn download(installer: &Installer) -> Result<PathBuf, String> {
    let failed = |e: &dyn std::fmt::Display| format!("Couldn't download the update: {e}");
    let bytes = agent()
        .get(&installer.url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec())
        .map_err(|e| failed(&e))?;
    if !matches(&bytes, &installer.sha256) {
        return Err("The downloaded file doesn't match its checksum, so it was not run.".into());
    }
    let folder = std::env::temp_dir().join(format!("linewright-update-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| failed(&e))?;
    let path = folder.join(&installer.name);
    std::fs::File::create(&path).and_then(|mut f| f.write_all(&bytes)).map_err(|e| failed(&e))?;
    Ok(path)
}

/// Starts the installer, letting Windows ask for administrator rights. False if it didn't start.
#[cfg(windows)]
pub fn run_installer(path: &std::path::Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(window: *const u8, verb: *const u16, file: *const u16, parameters: *const u16, folder: *const u16, show: i32) -> isize;
    }
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    // SAFETY: both strings end in a zero and outlive the call; the other pointers may be null
    let result = unsafe { ShellExecuteW(std::ptr::null(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    result > 32
}

#[cfg(not(windows))]
pub fn run_installer(_path: &std::path::Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, url: &str) -> Value {
        json!({ "tag_name": tag, "assets": [{ "name": "linewright_1.4.0_x64-setup.exe", "browser_download_url": url, "digest": "sha256:AB12" }] })
    }

    #[test]
    fn only_newer_versions_are_offered() {
        let r = release("v1.4.0", "");
        assert!(newer(&r, "1.3.1").is_some());
        assert!(newer(&r, "1.4.0").is_none());
        assert!(newer(&r, "1.10.0").is_none());
        assert!(newer(&release("nightly", ""), "1.3.1").is_none());
    }

    #[test]
    fn installers_come_only_from_this_project() {
        let ours = format!("{DOWNLOADS}v1.4.0/linewright_1.4.0_x64-setup.exe");
        let found = newer(&release("v1.4.0", &ours), "1.3.1").unwrap().installer;
        assert_eq!(found.is_some(), cfg!(all(windows, target_arch = "x86_64")));
        let elsewhere = release("v1.4.0", "https://example.com/linewright_1.4.0_x64-setup.exe");
        assert!(newer(&elsewhere, "1.3.1").unwrap().installer.is_none());
    }

    #[test]
    fn checksum_must_match() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches(b"abc", abc));
        assert!(!matches(b"abd", abc));
    }

    /// Needs the internet: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn github_answers() {
        let release = check("0.0.1").unwrap().expect("a published release");
        println!("{release:?}");
        assert!(numbers(&release.version).is_some());
    }
}
