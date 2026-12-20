// SPDX-License-Identifier: GPL-3.0-or-later
//! The engine's pipeline folders under Proton: one `blobs-<16 hex>` in `pipelines` for each host
//! (vkd3d-proton's build, its shader interface key and the driver's cache UUID), several GB each.
//! A driver or Proton update, or the descriptor heap or fault report switch, starts a new one and
//! leaves the old one behind. The launcher notes which folder each run used and removes a folder
//! no run used for [`KEEP_DAYS`]. On Windows the engine keeps one `blobs` folder, which is never
//! removed here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// How long a folder no run uses is kept: switching back within it needs no new preparation.
pub const KEEP_DAYS: u64 = 14;
/// Which run used which folder, beside the launcher's "prepared" marks.
const NOTES: &str = "suspect-pipeline-hosts.json";
const HOST_LINE: &str = "pipeline blobs: this host's entries";

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Used {
    /// Seconds since 1970.
    used: u64,
    /// The preparations last made in this folder.
    keys: Vec<String>,
}

fn host_folder(name: &str) -> bool {
    name.strip_prefix("blobs-").is_some_and(|h| h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The folder the engine says it used, from the start of its log (it says so at the first pipeline).
pub fn host_in_log(log: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(log).ok()?.take(1 << 20).read_to_end(&mut head).ok()?;
    host_of(&String::from_utf8_lossy(&head))
}

fn host_of(text: &str) -> Option<String> {
    let line = text.lines().find(|l| l.contains(HOST_LINE))?;
    line.split_whitespace().find_map(|w| w.strip_prefix("folder=")).filter(|f| host_folder(f)).map(str::to_string)
}

fn notes(cache: &Path) -> BTreeMap<String, Used> {
    std::fs::read(cache.join(NOTES)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(cache: &Path, notes: &BTreeMap<String, Used>) -> Result<(), String> {
    crate::home::write_atomic(&cache.join(NOTES), serde_json::to_string(notes).map_err(|e| e.to_string())?.as_bytes())
}

/// Notes that the run with this preparation key used `folder`.
pub fn note_used(cache: &Path, folder: &str, key: &str, now: u64) -> Result<(), String> {
    let mut all = notes(cache);
    for used in all.values_mut() {
        used.keys.retain(|k| k != key);
    }
    let used = all.entry(folder.to_string()).or_default();
    used.used = used.used.max(now);
    used.keys.push(key.to_string());
    save(cache, &all)
}

/// The newest change of the folder and of the folders directly in it (where the engine writes).
fn written(dir: &Path) -> u64 {
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| time(&e.path())).fold(time(dir), u64::max)
}

/// Removes the host folders no run used for [`KEEP_DAYS`], after forgetting the preparations
/// made in them. The names removed.
pub fn remove_stale(cache: &Path, now: u64) -> Vec<String> {
    let pipelines = cache.join("pipelines");
    let mut all = notes(cache);
    let stale: Vec<String> = std::fs::read_dir(&pipelines)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| host_folder(name))
        .filter(|name| {
            let last = all.get(name).map_or(0, |u| u.used).max(written(&pipelines.join(name)));
            now.saturating_sub(last) > KEEP_DAYS * 86_400
        })
        .collect();
    if stale.is_empty() {
        return Vec::new();
    }
    let keys: Vec<String> = stale.iter().filter_map(|name| all.get(name)).flat_map(|u| u.keys.clone()).collect();
    if crate::engine::unmark(cache, &keys).is_err() {
        return Vec::new();
    }
    let gone: Vec<String> = stale.into_iter().filter(|name| std::fs::remove_dir_all(pipelines.join(name)).is_ok()).collect();
    all.retain(|name, _| !gone.contains(name));
    let _ = save(cache, &all);
    gone
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;
    use std::path::PathBuf;

    const DAY: u64 = 86_400;
    const LINE: &str = "2026-12-19T13:54:55.648641Z  INFO bogdy_gpu::pipeline::blobs: pipeline blobs: this host's entries (vkd3d-proton's build, its shader interface key and the driver's cache UUID) folder=blobs-5a1c03e7d2b94f68 build=1f2e3d4c5b6a7980 interface_key=0a1b2c3d4e5f6071 cache_uuid=00112233445566778899aabbccddeeff\n";

    #[test]
    fn should_read_the_host_folder_from_the_engine_log() {
        let log = format!("2026-12-19T13:54:50Z  INFO bogdy: start\n{LINE}2026-12-19T13:54:56Z  INFO bogdy: more\n");
        assert_eq!(host_of(&log).as_deref(), Some("blobs-5a1c03e7d2b94f68"));
        assert_eq!(host_of("INFO bogdy: start\n"), None);
        assert_eq!(host_of(&LINE.replace("blobs-5a1c03e7d2b94f68", "blobs-../../x")), None, "only the engine's own folder names");
        assert_eq!(host_of(&LINE.replace("blobs-5a1c03e7d2b94f68", "blobs-5A1C03E7D2B94F68")), None);
        assert_eq!(host_of(&LINE.replace("pipeline blobs: this host's entries", "pipeline blobs: other")), None);
        let s = Scratch::new("host-log");
        let file = s.0.root.join("x-runtime.log");
        std::fs::write(&file, format!("{LINE}{}", "x".repeat(4 << 20))).unwrap();
        assert_eq!(host_in_log(&file).as_deref(), Some("blobs-5a1c03e7d2b94f68"));
        assert_eq!(host_in_log(&s.0.root.join("none.log")), None);
    }

    fn folder(cache: &Path, name: &str, days_old: u64) -> PathBuf {
        let dir = cache.join("pipelines").join(name);
        std::fs::create_dir_all(dir.join("00")).unwrap();
        std::fs::write(dir.join("00").join("entry"), "blob").unwrap();
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(days_old * DAY);
        for d in [dir.join("00"), dir.clone()] {
            std::fs::File::open(&d).unwrap().set_modified(then).unwrap();
        }
        dir
    }

    fn marks(cache: &Path, keys: &[&str]) {
        let m: std::collections::BTreeMap<&str, u64> = keys.iter().map(|k| (*k, 1)).collect();
        std::fs::write(cache.join("suspect-prepared.json"), serde_json::to_string(&m).unwrap()).unwrap();
    }

    fn marked(cache: &Path) -> Vec<String> {
        let m: std::collections::BTreeMap<String, u64> = serde_json::from_slice(&std::fs::read(cache.join("suspect-prepared.json")).unwrap()).unwrap();
        m.into_keys().collect()
    }

    #[test]
    fn should_remove_only_host_folders_no_run_used_for_two_weeks() {
        let s = Scratch::new("stale-hosts");
        let cache = s.0.root.join("suspect-cache");
        let now = crate::home::now();
        let old = folder(&cache, "blobs-aaaaaaaaaaaaaaaa", 30);
        let recent = folder(&cache, "blobs-bbbbbbbbbbbbbbbb", 30);
        let unnoted_old = folder(&cache, "blobs-cccccccccccccccc", 20);
        let unnoted_new = folder(&cache, "blobs-dddddddddddddddd", 3);
        let others: Vec<PathBuf> = ["blobs", "blobs-pix", "blobs-short", "shaders"].iter().map(|n| folder(&cache, n, 60)).collect();
        std::fs::write(cache.join("pipelines/created-pipelines.bin"), "list").unwrap();
        note_used(&cache, "blobs-aaaaaaaaaaaaaaaa", "k1", now - 15 * DAY).unwrap();
        note_used(&cache, "blobs-bbbbbbbbbbbbbbbb", "k2", now - 13 * DAY).unwrap();
        marks(&cache, &["k1", "k2", "k3"]);
        let mut gone = remove_stale(&cache, now);
        gone.sort();
        assert_eq!(gone, ["blobs-aaaaaaaaaaaaaaaa", "blobs-cccccccccccccccc"]);
        assert!(!old.exists() && !unnoted_old.exists());
        assert!(recent.exists(), "a run used it 13 days ago");
        assert!(unnoted_new.exists(), "written 3 days ago");
        assert!(others.iter().all(|o| o.exists()), "not a host folder");
        assert!(cache.join("pipelines/created-pipelines.bin").exists());
        assert_eq!(marked(&cache), ["k2", "k3"], "k1 was prepared in the removed folder");
        assert!(remove_stale(&cache, now).is_empty());
        assert!(!std::fs::read_to_string(cache.join("suspect-pipeline-hosts.json")).unwrap().contains("aaaa"));
    }

    #[test]
    fn should_keep_a_preparation_with_the_folder_it_used_last() {
        let s = Scratch::new("moved-key");
        let cache = s.0.root.join("suspect-cache");
        let now = crate::home::now();
        folder(&cache, "blobs-aaaaaaaaaaaaaaaa", 30);
        folder(&cache, "blobs-bbbbbbbbbbbbbbbb", 30);
        note_used(&cache, "blobs-aaaaaaaaaaaaaaaa", "k1", now - 20 * DAY).unwrap();
        note_used(&cache, "blobs-bbbbbbbbbbbbbbbb", "k1", now - DAY).unwrap();
        marks(&cache, &["k1"]);
        assert_eq!(remove_stale(&cache, now), ["blobs-aaaaaaaaaaaaaaaa"]);
        assert_eq!(marked(&cache), ["k1"]);
    }

    #[test]
    fn should_remove_nothing_when_the_marks_cannot_be_written() {
        let s = Scratch::new("marks-locked");
        let cache = s.0.root.join("suspect-cache");
        let now = crate::home::now();
        let old = folder(&cache, "blobs-aaaaaaaaaaaaaaaa", 30);
        note_used(&cache, "blobs-aaaaaaaaaaaaaaaa", "k1", now - 20 * DAY).unwrap();
        marks(&cache, &["k1"]);
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o555)).unwrap();
        let gone = remove_stale(&cache, now);
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(gone.is_empty());
        assert!(old.exists(), "its mark still says prepared");
        assert_eq!(marked(&cache), ["k1"]);
    }

    #[test]
    fn should_find_nothing_to_remove_without_a_cache() {
        let s = Scratch::new("no-cache");
        assert!(remove_stale(&s.0.root.join("suspect-cache"), crate::home::now()).is_empty());
    }
}
