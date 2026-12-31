//! Our own airport map on the NDs of the iniBuilds A350 and A380 (packages/msfs-a350-oans).
//!
//! The package only adds files. What makes an aircraft load it is one gauge line on each ND
//! in its panel.cfg, marked, so that it can be found and taken out again without a copy of
//! the file as it was: an iniBuilds update may have replaced it. The map covers the
//! aircraft's own, which then needs no token from the flight bag, so what AMDB Bridge added
//! there is taken out as well.

use super::{desktop, patcher};
use anyhow::{anyhow, Context, Result};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "amdb-a350-oans";
const MARK: &str = "//amdb-a350-oans";
/// In the installed package: which aircraft it was put into, so that an update of one is
/// told from an aircraft it was never wanted in.
const WANTED: &str = "aircraft.txt";

/// An aircraft the map fits.
pub struct Aircraft {
    pub id: &'static str,
    pub name: &'static str,
    pub package: &'static str,
    panel: &'static str,
    /// Each ND's texture, and the gauge line's address and place on it.
    displays: [(&'static str, &'static str); 2],
}

pub const A350: Aircraft = Aircraft {
    id: "a350",
    name: "iniBuilds A350",
    package: "inibuilds-aircraft-a350",
    panel: "SimObjects/Airplanes/A350/attachments/inibuilds/Function_Interior_A350/panel/panel.cfg",
    displays: [("$DU_INNER_L", "side=L,0,0,1638,1024"), ("$DU_INNER_R", "side=R,0,0,1638,1024")],
};

/// iniBuilds A350 for MSFS 2020 (the "V1"). Best-effort paths: on MSFS 2020 the aircraft
/// keeps its panel.cfg in the SimObject itself, not in an attachment, and names the ND
/// displays as the V2 does. Untested against a real install; where the layout differs,
/// nothing is written (install reports the panel is laid out differently).
pub const A350V1: Aircraft = Aircraft {
    id: "a350v1",
    name: "iniBuilds A350 (MSFS 2020)",
    package: "inibuilds-aircraft-a350",
    panel: "SimObjects/Airplanes/iniBuilds_A350_900/panel/panel.cfg",
    displays: [("$DU_INNER_L", "side=L,0,0,1638,1024"), ("$DU_INNER_R", "side=R,0,0,1638,1024")],
};

pub const A380: Aircraft = Aircraft {
    id: "a380",
    name: "iniBuilds A380",
    package: "inibuilds-aircraft-a380",
    panel: "SimObjects/Airplanes/inibuilds-a380/attachments/inibuilds/Function_A388_Interior/panel/panel.cfg",
    displays: [("$ND_CPT", "side=L&nd=full,0,0,768,1024"), ("$ND_FO", "side=R&nd=full,0,0,768,1024")],
};

pub const ALL: [&Aircraft; 3] = [&A350, &A350V1, &A380];

/// The aircraft's package: in this Community folder, or in MSFS 2024's Community2024 beside it.
fn home(community: &Path, a: &Aircraft) -> Option<PathBuf> {
    [community.to_path_buf(), community.with_file_name("Community2024")].into_iter().map(|c| c.join(a.package)).find(|p| p.join(a.panel).is_file())
}

/// Where the aircraft keeps its cockpit's panel.cfg, if it is installed here.
pub fn panel(community: &Path, a: &Aircraft) -> Option<PathBuf> {
    home(community, a).map(|p| p.join(a.panel))
}

/// The text without our lines.
fn without(text: &str) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = Vec::new();
    let mut lines = text.split(eol);
    while let Some(l) = lines.next() {
        if l.trim() == MARK {
            lines.next();
        } else {
            out.push(l);
        }
    }
    out.join(eol)
}

/// The text with a gauge line of ours on both NDs; None when it is not laid out as this
/// aircraft's is, with one gauge on each.
fn with(text: &str, a: &Aircraft) -> Option<String> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let clean = without(text);
    let mut out = Vec::new();
    let mut side = None;
    let mut added = 0;
    for l in clean.split(eol) {
        out.push(l.to_string());
        let t = l.trim();
        if t.starts_with('[') {
            side = None;
        } else if let Some(name) = t.strip_prefix("texture=") {
            side = a.displays.iter().find(|(d, _)| *d == name).map(|(_, s)| *s);
        } else if t.starts_with("htmlgauge") {
            if let Some(s) = side {
                if !t.starts_with("htmlgauge00=") {
                    return None;
                }
                out.push(MARK.to_string());
                out.push(format!("htmlgauge01={FOLDER}/oans.html?{s}"));
                added += 1;
            }
        }
    }
    (added == a.displays.len()).then(|| out.join(eol))
}

/// The A350 OANS shipped with this program: next to the executable once installed, or the
/// package in the source tree when run from a build folder.
pub fn bundled() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let here = dir.join("msfs").join(FOLDER);
    if here.join("manifest.json").is_file() {
        return Some(here);
    }
    dir.ancestors().map(|a| a.join("packages").join("msfs-a350-oans")).find(|p| p.join("manifest.json").is_file())
}

/// The version installed in this aircraft; None where it is not, or an update took it out.
pub fn state(community: &Path, a: &Aircraft) -> Option<String> {
    let text = fs::read_to_string(panel(community, a)?).ok()?;
    if with(&text, a)? != text {
        return None;
    }
    desktop::package_version(&community.join(FOLDER))
}

fn wanted(community: &Path) -> BTreeSet<String> {
    fs::read_to_string(community.join(FOLDER).join(WANTED)).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn set_wanted(community: &Path, ids: &BTreeSet<String>) -> Result<()> {
    let package = community.join(FOLDER);
    fs::write(package.join(WANTED), ids.iter().map(|i| format!("{i}\n")).collect::<String>())?;
    write_layout(&package)
}

/// Take out what AMDB Bridge appended to the aircraft's flight bags: a token for the
/// aircraft's own map, sent on a timer. Returns how many files it was in.
fn restore_flight_bags(package: &Path) -> Result<usize> {
    let layout = fs::read_to_string(package.join("layout.json")).unwrap_or_default();
    let mut restored = 0;
    let Ok(folders) = fs::read_dir(package.join("html_ui/Pages/VCockpit/Instruments")) else { return Ok(0) };
    for dir in folders.flatten().map(|e| e.path()) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| n.starts_with("ini-efb")) else { continue };
        let file = dir.join(format!("{name}.js"));
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let Some(at) = text.find("\n;/*amdb-bridge*/") else { continue };
        // The size iniBuilds ships is what is left when only ours was cut off.
        let rel = file.strip_prefix(package)?.to_string_lossy().replace('\\', "/");
        if patcher::layout_size(&layout, &rel).is_some_and(|n| n != at as u64) {
            log::warn!("{}: not as expected, left as it is", file.display());
            continue;
        }
        fs::write(&file, &text[..at]).with_context(|| format!("restore {}", file.display()))?;
        restored += 1;
    }
    Ok(restored)
}

fn write_panel(path: &Path, text: &str) -> Result<()> {
    fs::write(path, text).with_context(|| format!("write {}", path.display()))?;
    patcher::sync_layout_size(path)
}

/// layout.json for a package, from the files in it: the simulator loads what it lists.
pub(crate) fn write_layout(package: &Path) -> Result<()> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, out)?;
            } else {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(package, &mut files)?;
    files.sort();
    let mut content = Vec::new();
    for f in files {
        let rel = f.strip_prefix(package)?.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
        if rel == "layout.json" || rel == "manifest.json" {
            continue;
        }
        let meta = fs::metadata(&f)?;
        let secs = meta.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_secs();
        content.push(serde_json::json!({ "path": rel, "size": meta.len(), "date": (secs + 11_644_473_600) * 10_000_000 }));
    }
    fs::write(package.join("layout.json"), serde_json::to_string_pretty(&serde_json::json!({ "content": content }))?)?;
    Ok(())
}

pub fn install(community: &Path, a: &Aircraft) -> Result<Vec<String>> {
    let src = bundled().ok_or_else(|| anyhow!("the OANS files are missing from this installation - reinstall it"))?;
    let path = panel(community, a).ok_or_else(|| anyhow!("no {} in {}", a.name, community.display()))?;
    let text = fs::read_to_string(&path)?;
    // Before anything is written: a panel this does not know is left as it is.
    let new = with(&text, a).ok_or_else(|| anyhow!("this {}'s panel.cfg is laid out differently; nothing was changed", a.name))?;
    let mut ids = wanted(community);
    let dest = community.join(FOLDER);
    if dest.exists() {
        fs::remove_dir_all(&dest).with_context(|| format!("replace {}", dest.display()))?;
    }
    desktop::copy_dir(&src, &dest)?;
    ids.insert(a.id.to_string());
    set_wanted(community, &ids)?;
    if new != text {
        write_panel(&path, &new)?;
    }
    let mut notes = vec![format!("{}: OANS {} installed", a.name, desktop::package_version(&dest).unwrap_or_default())];
    let bags = home(community, a).map_or(Ok(0), |p| restore_flight_bags(&p))?;
    if bags > 0 {
        notes.push(format!("{}: flight bag back to iniBuilds' own, the original map is no longer served", a.name));
    }
    Ok(notes)
}

/// Add the lines again where the OANS is installed and an update took them out. Returns the
/// aircraft it was added to.
pub fn repatch(community: &Path) -> Result<Vec<&'static str>> {
    let mut done = Vec::new();
    let ids = wanted(community);
    for a in ALL.into_iter().filter(|a| ids.contains(a.id)) {
        let Some(path) = panel(community, a) else { continue };
        let text = fs::read_to_string(&path)?;
        let new = with(&text, a).ok_or_else(|| anyhow!("this {}'s panel.cfg is laid out differently", a.name))?;
        if new != text {
            write_panel(&path, &new)?;
            done.push(a.name);
        }
    }
    Ok(done)
}

/// Take the map out of one aircraft, and the package with it when no other has it.
pub fn remove(community: &Path, a: &Aircraft) -> Result<()> {
    if let Some(path) = panel(community, a) {
        let text = fs::read_to_string(&path)?;
        let clean = without(&text);
        if clean != text {
            write_panel(&path, &clean)?;
        }
    }
    let dest = community.join(FOLDER);
    if !dest.exists() {
        return Ok(());
    }
    let mut ids = wanted(community);
    ids.remove(a.id);
    if ids.is_empty() {
        fs::remove_dir_all(&dest).with_context(|| format!("remove {}", dest.display()))
    } else {
        set_wanted(community, &ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: &str = "[VCockpit01]\r\nsize_mm=1638, 1024\r\ntexture=$DU_INNER_L\r\nhtmlgauge00=W?DU_INNER_L\r\n\r\n[VCockpit02]\r\ntexture=$DU_INNER_R\r\nhtmlgauge00=W?DU_INNER_R\r\n\r\n[VCockpit03]\r\ntexture=$DU_CENTER_UPPER\r\nhtmlgauge00=W\r\nhtmlgauge01=C\r\n";

    /// The map is one program in two packages, since a package may only name its own files.
    #[test]
    fn the_fenix_has_the_same_map() {
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
        for f in ["oans-core.js", "oans-gauge.js"] {
            let of = |p: &str| fs::read_to_string(packages.join(p).join(f)).unwrap().replace('\r', "");
            assert!(of("msfs-a350-oans/html_ui/Pages/VCockpit/Instruments/amdb-a350-oans") == of("msfs-a320-oans/html_ui/Pages/VCockpit/Instruments/amdb-oans"), "{f} differs");
        }
    }

    const CFG380: &str = "[VCockpit01]\ntexture=$PFD_CPT\nhtmlgauge00=W\nhtmlgauge01=C\n[VCockpit02]\ntexture=$ND_CPT\nhtmlgauge00=W?ND_L\n[VCockpit04]\ntexture=$ND_FO\nhtmlgauge00=W?ND_R\n";

    #[test]
    fn goes_on_both_nds_and_comes_off_cleanly() {
        let on = with(CFG, &A350).unwrap();
        assert!(on.contains("htmlgauge00=W?DU_INNER_L\r\n//amdb-a350-oans\r\nhtmlgauge01=amdb-a350-oans/oans.html?side=L,0,0,1638,1024\r\n\r\n[VCockpit02]"));
        assert!(on.contains("oans.html?side=R,") && on.matches(MARK).count() == 2);
        assert_eq!(with(&on, &A350).unwrap(), on, "once");
        assert_eq!(without(&on), CFG);
        assert!(with("[VCockpit01]\ntexture=$DU_INNER_L\nhtmlgauge00=W\n", &A350).is_none(), "one display is not enough");
        assert!(with(&CFG.replace("W?DU_INNER_L", "W?DU_INNER_L\r\nhtmlgauge01=THEIRS"), &A350).is_none(), "a second gauge of theirs is not written over");
        let on = with(CFG380, &A380).unwrap();
        assert!(on.contains("htmlgauge00=W?ND_L\n//amdb-a350-oans\nhtmlgauge01=amdb-a350-oans/oans.html?side=L&nd=full,0,0,768,1024\n[VCockpit04]"));
        assert_eq!(without(&on), CFG380);
    }

    fn aircraft(community: &Path, a: &Aircraft, cfg: &str) -> PathBuf {
        let path = community.join(a.package).join(a.panel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, cfg).unwrap();
        let bag = format!("html_ui/Pages/VCockpit/Instruments/ini-efb-{}/ini-efb-{}.js", a.id, a.id);
        fs::create_dir_all(community.join(a.package).join(&bag).parent().unwrap()).unwrap();
        fs::write(community.join(a.package).join(&bag), "theirs();\n;/*amdb-bridge*/ours();\n").unwrap();
        let entry = |p: &str, n: usize| format!("{{\"path\": \"{}\", \"size\": {n}, \"date\": 1}}", p.to_ascii_lowercase());
        fs::write(community.join(a.package).join("layout.json"), format!("{{\"content\": [{}, {}]}}", entry(a.panel, cfg.len()), entry(&bag, "theirs();".len()))).unwrap();
        community.join(a.package).join(bag)
    }

    #[test]
    fn each_aircraft_has_it_or_not_on_its_own() {
        let root = std::env::temp_dir().join(format!("amdb-a350-oans-{}", std::process::id()));
        let main = root.join("Community");
        fs::create_dir_all(&main).unwrap();
        let bag = aircraft(&main, &A350, CFG);
        // MSFS 2024 may have an aircraft in the folder beside it.
        aircraft(&root.join("Community2024"), &A380, CFG380);
        assert_eq!(install(&main, &A350).unwrap().len(), 2);
        assert!(state(&main, &A350).is_some() && state(&main, &A380).is_none());
        assert_eq!(fs::read_to_string(&bag).unwrap(), "theirs();", "the flight bag is theirs again");
        let cfg = panel(&main, &A350).unwrap();
        let layout = fs::read_to_string(main.join(A350.package).join("layout.json")).unwrap();
        assert!(layout.contains(&format!("\"size\": {}", fs::metadata(&cfg).unwrap().len())));
        assert!(fs::read_to_string(main.join(FOLDER).join("layout.json")).unwrap().contains("instruments/amdb-a350-oans/oans-core.js"));
        install(&main, &A380).unwrap();
        assert!(state(&main, &A350).is_some() && state(&main, &A380).is_some());
        fs::write(&cfg, CFG).unwrap();
        assert_eq!(repatch(&main).unwrap(), ["iniBuilds A350"], "back after an update");
        assert!(repatch(&main).unwrap().is_empty(), "once");
        remove(&main, &A350).unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), CFG);
        assert!(state(&main, &A380).is_some(), "the other keeps it");
        assert!(repatch(&main).unwrap().is_empty(), "and it does not come back to the one it left");
        remove(&main, &A380).unwrap();
        assert_eq!(fs::read_to_string(panel(&main, &A380).unwrap()).unwrap(), CFG380);
        assert!(!main.join(FOLDER).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
