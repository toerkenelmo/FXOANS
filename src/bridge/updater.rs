//! FX OANS brings itself up to date from its GitHub releases, without asking: the newest
//! release's setup is downloaded, checked against the hash GitHub gives for it, and run
//! silently once no simulator is running.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPO: &str = "toerkenelmo/FXOANS";
/// Released before the numbers started again at 0.0.1, so lower than they look.
const RETIRED: [&str; 2] = ["1.0.0", "1.0.1"];
const LARGEST: u64 = 100 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    size: u64,
    sha256: String,
}

fn parts(v: &str) -> Option<[u32; 3]> {
    let n = v.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u32>>>()?;
    n.try_into().ok()
}

/// The newest release later than `current` that has a setup, pre-releases included.
fn newest(releases: &Value, current: &str) -> Option<Release> {
    let now = parts(current)?;
    let found = releases.as_array()?.iter().filter(|r| r["draft"] != true).filter_map(|r| {
        let version = r["tag_name"].as_str()?.strip_prefix('v')?;
        let n = parts(version).filter(|n| *n > now && !RETIRED.contains(&version))?;
        let name = format!("FX-OANS-Setup-{version}.exe");
        let a = r["assets"].as_array()?.iter().find(|a| a["name"] == name.as_str() && a["state"] == "uploaded")?;
        let sha256 = a["digest"].as_str()?.strip_prefix("sha256:").filter(|h| h.len() == 64)?.to_ascii_lowercase();
        let size = a["size"].as_u64().filter(|s| (1..=LARGEST).contains(s))?;
        // Put together here rather than taken from the answer: only ever this repository.
        Some((n, Release { version: version.into(), url: format!("https://github.com/{REPO}/releases/download/v{version}/{name}"), size, sha256 }))
    });
    found.max_by_key(|(n, _)| *n).map(|(_, r)| r)
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(seconds))).https_only(true).user_agent("FX-OANS").build().new_agent()
}

pub fn check(current: &str) -> Result<Option<Release>> {
    let text = agent(30).get(format!("https://api.github.com/repos/{REPO}/releases?per_page=20")).call()?.body_mut().read_to_string()?;
    Ok(newest(&serde_json::from_str(&text)?, current))
}

fn dir() -> PathBuf {
    super::settings::app_dir().join("updates")
}

/// A setup that is what GitHub said it would be. The file stays open against writing until it
/// has been started, so that nothing can take its place in between.
pub struct Setup {
    pub version: String,
    path: PathBuf,
    _held: File,
}

pub fn download(r: &Release) -> Result<Setup> {
    download_to(&dir(), r)
}

fn download_to(dir: &Path, r: &Release) -> Result<Setup> {
    fs::create_dir_all(dir)?;
    // Setups of earlier updates have done their work.
    for old in fs::read_dir(dir)?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("FX-OANS-Setup-")) {
        let _ = fs::remove_file(old.path());
    }
    let path = dir.join(format!("FX-OANS-Setup-{}.exe", r.version));
    let mut resp = agent(900).get(&r.url).call()?;
    let mut from = resp.body_mut().with_config().limit(r.size + 1).reader();
    let mut file = File::create(&path).with_context(|| format!("write {}", path.display()))?;
    std::io::copy(&mut from, &mut file)?;
    file.flush()?;
    drop(file);
    let held = verify(&path, r).inspect_err(|_| drop(fs::remove_file(&path)))?;
    Ok(Setup { version: r.version.clone(), path, _held: held })
}

/// The file, open and readable only, if it is the one `r` describes.
fn verify(path: &Path, r: &Release) -> Result<File> {
    let mut open = fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 1); // FILE_SHARE_READ
    let mut file = open.open(path)?;
    let (mut hash, mut size, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        size += n as u64;
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != r.size || got != r.sha256 {
        bail!("the download of {} is not the file GitHub describes", r.version);
    }
    Ok(file)
}

/// Whether this version was already tried in the last day: one that does not install must not
/// close the program over and over.
pub fn tried(r: &Release) -> bool {
    let mark = dir().join("tried.txt");
    let recent = fs::metadata(&mark).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e < Duration::from_secs(86_400));
    recent && fs::read_to_string(&mark).is_ok_and(|v| v.trim() == r.version)
}

impl Setup {
    /// Start it without a window. It asks this copy to quit, replaces it and opens the new one,
    /// with its window if `window` and serving if `serving`.
    pub fn start(&self, window: bool, serving: bool) -> Result<()> {
        fs::write(dir().join("tried.txt"), &self.version)?;
        let how = format!("/UPDATE=t{}{}", if window { "w" } else { "" }, if serving { "s" } else { "" });
        std::process::Command::new(&self.path)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", &how])
            .arg(format!("/LOG={}", dir().join("setup.log").display()))
            .spawn()
            .map_err(|e| anyhow!("the setup did not start: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, asset: &str) -> Value {
        json!({"tag_name":tag,"draft":false,"prerelease":true,"assets":[{"name":asset,"state":"uploaded","size":10,"digest":format!("sha256:{}","A".repeat(64))}]})
    }

    #[test]
    fn the_newest_release_with_a_setup_is_taken() {
        let ours = |v: &str| release(&format!("v{v}"), &format!("FX-OANS-Setup-{v}.exe"));
        let all = json!([ours("1.0.1"), ours("1.0.0"), ours("0.0.4"), ours("0.0.10"), release("v0.0.11", "FX-OANS-Setup-0.0.4.exe"), release("v0.0.12-beta", "x.exe"), ours("0.0.9")]);
        let r = newest(&all, "0.0.4").unwrap();
        assert_eq!(r.version, "0.0.10", "by number, not by text; the retired 1.0.x and one without its setup are passed over");
        assert_eq!(r.url, "https://github.com/toerkenelmo/FXOANS/releases/download/v0.0.10/FX-OANS-Setup-0.0.10.exe");
        assert_eq!(newest(&all, "0.0.10"), None);
        let mut draft = ours("0.0.20");
        draft["draft"] = json!(true);
        let mut unhashed = ours("0.0.21");
        unhashed["assets"][0]["digest"] = Value::Null;
        assert_eq!(newest(&json!([draft, unhashed]), "0.0.4"), None);
        assert_eq!(newest(&json!({"message":"rate limit"}), "0.0.4"), None);
    }

    #[test]
    fn a_changed_setup_is_refused() {
        let path = std::env::temp_dir().join(format!("fx-oans-verify-{}", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        let mut r = Release { version: "0.0.9".into(), url: String::new(), size: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into() };
        let held = verify(&path, &r).unwrap();
        #[cfg(windows)]
        assert!(fs::write(&path, b"xyz").is_err(), "held against writing");
        drop(held);
        r.sha256 = "0".repeat(64);
        assert!(verify(&path, &r).is_err());
        fs::remove_file(&path).unwrap();
    }

    #[test]
    #[ignore = "network"]
    fn the_published_setup_downloads() {
        let r = check("0.0.2").unwrap().expect("a release after 0.0.2");
        let to = std::env::temp_dir().join(format!("fx-oans-dl-{}", std::process::id()));
        let s = download_to(&to, &r).unwrap();
        println!("{} {}", s.version, fs::metadata(&s.path).unwrap().len());
        drop(s);
        fs::remove_dir_all(&to).unwrap();
    }
}
