// SPDX-License-Identifier: GPL-3.0-or-later
//! VIctory Suspect's own folders (`%LOCALAPPDATA%\VIctorySuspect`) and the launcher's settings file.
//!
//! Nothing of another edition is read or written here: the import (`import.rs`) is the only place
//! that looks at a VIctory Bogdy installation, read-only and when the player asks.
//!
//! `VICTORY_SUSPECT_HOME=<absolute folder>` moves everything (tests and benchmark runs with
//! separate data).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "VIctorySuspect";
pub const ENGINE_EXE: &str = "victory-suspect.exe";
pub const GAME_EXE: &str = "game_scarlett_master.exe";
pub const CACHE_FOLDER: &str = "suspect-cache";

#[derive(Clone, Debug)]
pub struct Home {
    pub root: PathBuf,
}

impl Home {
    pub fn find() -> Result<Home, String> {
        if let Some(asked) = std::env::var_os("VICTORY_SUSPECT_HOME").filter(|v| !v.is_empty()) {
            let root = PathBuf::from(asked);
            if !root.is_absolute() {
                return Err("VICTORY_SUSPECT_HOME must be an absolute folder".into());
            }
            return Ok(Home { root });
        }
        Ok(Home { root: local_app_data()?.join(FOLDER) })
    }

    pub fn launcher(&self) -> PathBuf {
        self.root.join("launcher")
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
    pub fn bench(&self) -> PathBuf {
        self.root.join("bench")
    }
    pub fn reports(&self) -> PathBuf {
        self.root.join("reports")
    }
    /// The mod menu and the player's own mods (`mods.rs`).
    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }
    /// The engine's cache: the folder the player chose, else our own.
    pub fn cache(&self) -> PathBuf {
        crate::cachesize::engine_cache_in(&self.root)
    }
    pub fn config_file(&self) -> PathBuf {
        self.launcher().join("config.json")
    }
}

#[cfg(windows)]
pub fn local_app_data() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| "LOCALAPPDATA is not set".into())
}

#[cfg(target_os = "linux")]
pub fn local_app_data() -> Result<PathBuf, String> {
    crate::platform::data_home(&crate::linux::env).ok_or_else(|| "HOME is not set".into())
}

/// A path as the engine names it: Windows' own, or Wine's `Z:` form on Linux.
#[cfg(windows)]
pub fn engine_path(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(target_os = "linux")]
pub fn engine_path(path: &Path) -> String {
    crate::platform::wine_path(&path.to_string_lossy())
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Writes a whole file or leaves the old one: a temporary file beside it, then a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = path.with_extension(format!("{}-{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let done = std::fs::File::create(&part)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&part, path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()));
    }
    Ok(())
}

/// How the card's memory is managed (see `vram.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct VramChoice {
    /// "auto" (by this card's budget), "engine" (nothing is sent) or "custom".
    pub profile: String,
    pub guard: bool,
    /// Share of the budget the layer stays under; 0: the engine's own.
    pub target_pct: u32,
    pub kept_mips_mb: u32,
    pub stream_budget_mb: u32,
    pub card_budget_mb: u32,
    pub inflate_cache_mb: u32,
}

impl Default for VramChoice {
    fn default() -> Self {
        Self { profile: "auto".into(), guard: true, target_pct: 0, kept_mips_mb: 0, stream_budget_mb: 0, card_budget_mb: 0, inflate_cache_mb: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// "", "en" or "es" (empty: Windows' language).
    pub lang: String,
    pub game_dir: String,
    /// The engine version to play.
    pub selected: String,
    /// "stable" or "experimental": which signed channel the update check reads.
    pub channel: String,
    /// The console picture profile; empty: the in-game menu's.
    pub picture: String,
    /// The game menu options chosen for a start (`options.rs`); a missing key is "as in the game menu".
    pub options: BTreeMap<String, String>,
    pub vram: VramChoice,
    /// Experimental engine switches the player turned on (`engine.rs` EXPERIMENTS).
    pub experiments: BTreeMap<String, String>,
    /// The player's own MFG Unlocker DLL (`unlocker.rs`), set only through `mfg_unlocker_set`;
    /// empty: none.
    pub mfg_unlocker: String,
    pub skip_intro: bool,
    /// Bogdy Menu in the game (`mods.rs`): on for every player from v1.0.1 (the owner's choice),
    /// who can turn it off on the Mods page.
    pub mod_menu: bool,
    /// The last round of new defaults this file was given ([`DEFAULTS_ROUND`]); VIctory Bogdy's
    /// launcher keeps the same `defaults_round` in its config. Missing from a saved file means 0,
    /// not the new file's round.
    #[serde(default)]
    pub defaults_round: u32,
    /// Every time between presents to a file of its own: percentiles and lows.
    pub measure: bool,
    /// DRED on every start (normally only after a GPU hang).
    pub dred: bool,
    pub backups_dir: String,
    pub check_updates: bool,
    pub close_to_game: bool,
    /// The versions whose saved games were copied before their first start, and news already seen.
    pub news_seen: String,
    /// Linux: the Proton folder to start with (empty: the one linux::find_proton finds).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub linux_proton: String,
    /// Linux: PROTON_VKD3D_DESCRIPTOR_HEAP=1 on every start, or never from the launcher (none: where `linux::identify` finds that it is needed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linux_descriptor_heap: Option<bool>,
    /// Linux: `fault` in VKD3D_CONFIG on every start, for vkd3d-proton's report of a lost device.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub linux_fault_report: bool,
    /// What a later version keeps here and this one does not know: handed back as it was.
    #[serde(flatten)]
    pub later: BTreeMap<String, serde_json::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lang: String::new(),
            game_dir: String::new(),
            selected: String::new(),
            channel: "stable".into(),
            picture: String::new(),
            options: BTreeMap::new(),
            vram: VramChoice::default(),
            experiments: BTreeMap::new(),
            mfg_unlocker: String::new(),
            skip_intro: true,
            mod_menu: true,
            defaults_round: DEFAULTS_ROUND,
            measure: true,
            dred: false,
            backups_dir: String::new(),
            check_updates: true,
            close_to_game: false,
            news_seen: String::new(),
            linux_proton: String::new(),
            linux_descriptor_heap: None,
            linux_fault_report: false,
            later: BTreeMap::new(),
        }
    }
}

impl Config {
    /// The saved settings; a file that cannot be read is set aside, never overwritten.
    pub fn load(home: &Home) -> Config {
        let file = home.config_file();
        let Ok(text) = std::fs::read_to_string(&file) else { return Config::default() };
        match serde_json::from_str::<Config>(text.trim_start_matches('\u{feff}')) {
            Ok(mut c) => {
                c.picture = crate::options::picture_name(&c.picture).to_string();
                let round = c.defaults_round;
                new_defaults(&mut c);
                // A file of an earlier launcher is written back at once, renamed switches included
                // (round 2), so it says what this launcher starts with.
                if c.defaults_round != round {
                    let _ = c.save(home);
                }
                c
            }
            Err(_) => {
                let _ = std::fs::rename(&file, file.with_extension(format!("broken-{}.json", now())));
                Config::default()
            }
        }
    }

    pub fn save(&self, home: &Home) -> Result<(), String> {
        write_atomic(&home.config_file(), serde_json::to_string_pretty(self).map_err(|e| e.to_string())?.as_bytes())
    }

    pub fn game_ok(&self) -> bool {
        game_folder_ok(Path::new(&self.game_dir))
    }
}

/// Rounds of new defaults given once to a saved file of an earlier launcher:
/// 1 (v1.0.1): the mod menu on, which v1.0.0 wrote down as off for everyone.
/// 2 (v1.1): the engine switches the player chose, under their new names (`SUSPECT_*`), with
/// the values chosen.
pub const DEFAULTS_ROUND: u32 = 2;

/// The new defaults a saved file has not had yet, each round once: a player who turns the mod
/// menu off afterwards keeps it off.
fn new_defaults(c: &mut Config) {
    if c.defaults_round < 1 {
        c.mod_menu = true;
    }
    if c.defaults_round < 2 {
        c.experiments = std::mem::take(&mut c.experiments)
            .into_iter()
            .map(|(k, v)| (crate::engine::current_name(&k), v))
            .collect();
    }
    c.defaults_round = c.defaults_round.max(DEFAULTS_ROUND);
}

pub fn game_folder_ok(dir: &Path) -> bool {
    dir.is_absolute() && dir.join(GAME_EXE).is_file()
}

/// The folder with the game's program: the one picked or one directly inside it.
pub fn game_folder_in(picked: &Path) -> Option<PathBuf> {
    if game_folder_ok(picked) {
        return Some(picked.to_path_buf());
    }
    std::fs::read_dir(picked).ok()?.flatten().map(|e| e.path()).find(|p| game_folder_ok(p))
}

#[cfg(test)]
pub(crate) mod scratch {
    use super::*;

    /// A home of its own for a test, deleted at the end.
    pub struct Scratch(pub Home);
    impl Scratch {
        pub fn new(name: &str) -> Scratch {
            let root = std::env::temp_dir().join(format!("victory-suspect-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Scratch(Home { root })
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_settings_and_set_a_broken_file_aside() {
        let s = scratch::Scratch::new("config");
        let mut c = Config::load(&s.0);
        assert_eq!(c, Config::default());
        c.options.insert("upscaler".into(), "dlss".into());
        c.vram.profile = "custom".into();
        c.save(&s.0).unwrap();
        assert_eq!(Config::load(&s.0), c);
        std::fs::write(s.0.config_file(), r#"{"lang": "es", "of_a_later_version": {"a": 1}}"#).unwrap();
        let later = Config::load(&s.0);
        later.save(&s.0).unwrap();
        assert!(later.lang == "es" && std::fs::read_to_string(s.0.config_file()).unwrap().contains("of_a_later_version"));
        std::fs::write(s.0.config_file(), "{ not json").unwrap();
        assert_eq!(Config::load(&s.0), Config::default());
        let kept = std::fs::read_dir(s.0.launcher()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("broken"));
        assert!(kept, "the unreadable file is kept aside");
    }

    #[test]
    fn should_turn_the_mod_menu_on_once_for_a_file_of_an_earlier_launcher() {
        let s = scratch::Scratch::new("defaults");
        assert!(Config::default().mod_menu, "a new player has the menu on");
        std::fs::create_dir_all(s.0.launcher()).unwrap();
        std::fs::write(s.0.config_file(), r#"{"selected": "v1.0.0", "mod_menu": false}"#).unwrap();
        let mut c = Config::load(&s.0);
        assert_eq!((c.mod_menu, c.defaults_round, c.selected.as_str()), (true, DEFAULTS_ROUND, "v1.0.0"));
        c.mod_menu = false;
        c.save(&s.0).unwrap();
        assert!(!Config::load(&s.0).mod_menu, "turned off after the round: it stays off");
        std::fs::write(s.0.config_file(), r#"{"mod_menu": false, "defaults_round": 7}"#).unwrap();
        let later = Config::load(&s.0);
        assert_eq!((later.mod_menu, later.defaults_round), (false, 7), "a later launcher's round is kept");
    }

    #[test]
    fn should_rename_the_saved_switches_once_and_keep_their_values() {
        let s = scratch::Scratch::new("renamed");
        std::fs::create_dir_all(s.0.launcher()).unwrap();
        // A v1.0.1 file (round 1) with the switches its owner chose.
        let old = concat!("BOG", "DY_");
        let file = format!(
            r#"{{"defaults_round": 1, "experiments": {{"{old}DSTORAGE_WORKERS": "4", "{old}NV_HOLD_FREED_VIEWS": "1"}}}}"#
        );
        std::fs::write(s.0.config_file(), file).unwrap();
        let c = Config::load(&s.0);
        let want: BTreeMap<String, String> = [("SUSPECT_DSTORAGE_WORKERS", "4"), ("SUSPECT_NV_HOLD_FREED_VIEWS", "1")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        assert_eq!((c.experiments.clone(), c.defaults_round), (want.clone(), DEFAULTS_ROUND));
        let saved: Config = serde_json::from_str(&std::fs::read_to_string(s.0.config_file()).unwrap()).unwrap();
        assert_eq!((saved.experiments, saved.defaults_round), (want.clone(), DEFAULTS_ROUND), "written back at once");
        c.save(&s.0).unwrap();
        assert_eq!(Config::load(&s.0).experiments, want, "saved under the new names, renamed once");
    }

    #[test]
    fn should_find_the_game_in_the_picked_folder_or_one_inside() {
        let s = scratch::Scratch::new("game");
        let inside = s.0.root.join("pick").join("build");
        std::fs::create_dir_all(&inside).unwrap();
        assert_eq!(game_folder_in(&s.0.root.join("pick")), None);
        std::fs::write(inside.join(GAME_EXE), "x").unwrap();
        assert_eq!(game_folder_in(&s.0.root.join("pick")), Some(inside.clone()));
        assert_eq!(game_folder_in(&inside), Some(inside));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_give_the_engine_wine_paths() {
        assert_eq!(engine_path(Path::new("/tmp/x y/")), r"Z:\tmp\x y");
    }

    #[cfg(windows)]
    #[test]
    fn should_keep_windows_paths_as_they_are() {
        assert_eq!(engine_path(Path::new(r"C:\Games\The Game\")), r"C:\Games\The Game\");
    }

    #[test]
    fn should_keep_the_chosen_proton_and_write_nothing_when_there_is_none() {
        assert!(!serde_json::to_string(&Config::default()).unwrap().contains("linux_proton"));
        let c: Config = serde_json::from_str(r#"{"linux_proton": "/opt/proton"}"#).unwrap();
        assert!(c.linux_proton == "/opt/proton" && c.later.is_empty());
    }

    #[test]
    fn should_leave_the_descriptor_heap_to_the_launcher_until_the_player_chooses() {
        assert_eq!(Config::default().linux_descriptor_heap, None);
        assert!(!serde_json::to_string(&Config::default()).unwrap().contains("linux_descriptor_heap"));
        for (text, choice) in [(r#""linux_descriptor_heap":true"#, true), (r#""linux_descriptor_heap":false"#, false)] {
            let c: Config = serde_json::from_str(&format!("{{{text}}}")).unwrap();
            assert!(c.linux_descriptor_heap == Some(choice) && c.later.is_empty());
            assert!(serde_json::to_string(&c).unwrap().contains(text));
        }
        let c: Config = serde_json::from_str(r#"{"linux_descriptor_heap": null}"#).unwrap();
        assert_eq!(c.linux_descriptor_heap, None, "the window's Automatic");
    }

    #[test]
    fn should_leave_the_fault_report_off_and_write_it_only_when_on() {
        assert!(!Config::default().linux_fault_report);
        assert!(!serde_json::to_string(&Config::default()).unwrap().contains("linux_fault_report"));
        let c: Config = serde_json::from_str(r#"{"linux_fault_report": true}"#).unwrap();
        assert!(c.linux_fault_report && c.later.is_empty());
        assert!(serde_json::to_string(&c).unwrap().contains(r#""linux_fault_report":true"#));
    }
}
