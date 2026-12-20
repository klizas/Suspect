// SPDX-License-Identifier: GPL-3.0-or-later
//! Starts the engine: the installed versions, the environment and arguments of a start (the same
//! for a preparation, because the switches are part of what a prepared pipeline is known by), the
//! preparation with its progress, the run itself and what is noted when it ends.
//!
//! The engine keeps its `SUSPECT_*` names (it is a modified VIctory Bogdy and follows its source);
//! none is taken from the PC's own environment, where another edition may have left some.

use crate::gpu::Pc;
use crate::home::{self, Config, Home, ENGINE_EXE, GAME_EXE};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const TITLE: &str = crate::storage::TITLE;
const NOTE: &str = "suspect-install.json";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---- installed versions ----

/// What the launcher wrote in a version's folder when it installed it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Installed {
    pub tag: String,
    pub version: String,
    /// "signed" (from a signed manifest) or "local" (a build the player added).
    pub source: String,
    pub exe_sha256: String,
    pub installed: u64,
    /// Files the version needs and does not have.
    #[serde(skip_deserializing)]
    pub missing: Vec<String>,
}

const NEEDED: [&str; 3] = ["SDL3.dll", "D3D12\\D3D12Core.dll", "shader-replace"];
const VISUAL_C: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

pub fn missing(dir: &Path) -> Vec<String> {
    let system = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32"));
    let here = |n: &str| n.split('\\').fold(dir.to_path_buf(), |p, part| p.join(part)).exists();
    NEEDED
        .iter()
        .filter(|n| !here(n))
        .chain(VISUAL_C.iter().filter(|_| cfg!(windows)).filter(|n| !here(n) && !system.as_ref().is_some_and(|s| s.join(n).is_file())))
        .map(|n| (*n).to_string())
        .collect()
}

/// A version folder's name is its tag: letters, digits, dots and dashes only.
pub fn tag_ok(tag: &str) -> bool {
    (1..=64).contains(&tag.len()) && tag.starts_with('v') && !tag.contains("..") && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// `(1, 0, 0, "alpha.2")`-like order: a pre-release comes before its release.
pub fn version_key(v: &str) -> (u64, u64, u64, bool, Vec<(u64, String)>) {
    let v = v.trim_start_matches('v');
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut n = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let parts = pre.split('.').filter(|p| !p.is_empty()).map(|p| p.parse::<u64>().map_or_else(|_| (u64::MAX, p.to_string()), |n| (n, String::new()))).collect();
    (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0), pre.is_empty(), parts)
}

pub fn installed(home: &Home) -> Vec<Installed> {
    let mut out: Vec<Installed> = std::fs::read_dir(home.versions())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let (dir, tag) = (e.path(), e.file_name().into_string().ok()?);
            if !tag_ok(&tag) || !dir.join(ENGINE_EXE).is_file() {
                return None;
            }
            let mut i: Installed = std::fs::read(dir.join(NOTE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            if i.version.is_empty() {
                i.version = tag.trim_start_matches('v').to_string();
            }
            i.tag = tag;
            i.missing = missing(&dir);
            Some(i)
        })
        .collect();
    out.sort_by(|a, b| version_key(&b.version).cmp(&version_key(&a.version)).then(b.installed.cmp(&a.installed)));
    out
}

/// The installed version a benchmark side names ([`crate::bench::Variant::engine`]): the
/// latest installed (by when) of the tag itself and the tags that begin with it and a dash.
/// So "v1.0.1" is the second build "v1.0.1-local-283ec7ed", installed after the first one
/// tagged "v1.0.1"; "=v1.0.1" is that very tag only. `None` when none matches: a benchmark
/// never falls back to another version, as [`chosen`] does for a normal start.
pub fn named(home: &Home, want: &str) -> Option<Installed> {
    named_in(installed(home), want)
}

fn named_in(all: Vec<Installed>, want: &str) -> Option<Installed> {
    if let Some(exact) = want.strip_prefix('=') {
        return all.into_iter().find(|i| !exact.is_empty() && i.tag == exact);
    }
    if want.is_empty() {
        return None;
    }
    let prefix = format!("{want}-");
    all.into_iter()
        .filter(|i| i.tag == want || i.tag.starts_with(&prefix))
        .max_by(|a, b| a.installed.cmp(&b.installed).then_with(|| a.tag.cmp(&b.tag)))
}

/// The version to play: the chosen one, else the newest installed.
pub fn chosen(home: &Home, cfg: &Config) -> Option<Installed> {
    let mut all = installed(home);
    let at = all.iter().position(|i| i.tag == cfg.selected).unwrap_or(0);
    (at < all.len()).then(|| all.swap_remove(at))
}

pub fn note_installed(dir: &Path, i: &Installed) -> Result<(), String> {
    home::write_atomic(&dir.join(NOTE), serde_json::to_string_pretty(i).map_err(|e| e.to_string())?.as_bytes())
}

// ---- the experimental switches ----

pub struct Experiment {
    pub key: &'static str,
    pub values: &'static [&'static str],
    /// What it is for: "fps", "stutter", "vram" or "stability".
    pub aim: &'static str,
    /// The first engine version that reads it ("": every one). An older engine is not given it: one
    /// it does not know would rename its list of ready pipelines and make it prepare them all again.
    pub since: &'static str,
}

const fn x(key: &'static str, values: &'static [&'static str], aim: &'static str) -> Experiment {
    Experiment { key, values, aim, since: "" }
}

/// One that engine 1.0.1 brought.
const fn x101(key: &'static str, values: &'static [&'static str], aim: &'static str) -> Experiment {
    Experiment { key, values, aim, since: "1.0.1" }
}

/// Every one off unless the player turns it on; each documented in `engine/docs/environment-variables.md`
/// and measured on its own (`TEST_RESULTS.md`).
pub const EXPERIMENTS: &[Experiment] = &[
    x("SUSPECT_NV_SKIP_EMPTY_DRAWS", &["1"], "fps"),
    x("SUSPECT_NV_FEED_QUEUES", &["1"], "fps"),
    x("SUSPECT_NV_CORE_THREADS", &["main", "busiest"], "fps"),
    x("SUSPECT_THIN_BOOST", &["highest"], "fps"),
    x("SUSPECT_THIN_REWRITE_BOOST", &["1"], "fps"),
    x("SUSPECT_DSTORAGE_WORKERS", &["4", "6"], "stutter"),
    x("SUSPECT_NV_DSTORAGE_PRIORITY", &["above", "normal", "below"], "stutter"),
    x("SUSPECT_NV_DSTORAGE_YIELD_MS", &["1", "2", "4", "8"], "stutter"),
    x("SUSPECT_NV_PRELOAD_L3", &["1"], "stutter"),
    x("SUSPECT_HEAP_KIND_LOCKS", &["1"], "stutter"),
    x("SUSPECT_VSYNC_HOLD", &["1"], "stutter"),
    x("SUSPECT_NV_ALIAS_SHARE_BY_NEED", &["1"], "vram"),
    x("SUSPECT_NV_DLSSG_RELEASE_WHEN_OFF", &["1"], "vram"),
    x("SUSPECT_NV_RESIDENCY_PRIORITY", &["1"], "vram"),
    x("SUSPECT_DLSS_KEEP_SR", &["auto"], "vram"),
    x("SUSPECT_NV_HOLD_FREED_VIEWS", &["1"], "stability"),
    x("SUSPECT_NV_WINDOW_WAIT", &["1"], "stability"),
    x("SUSPECT_ASYNC_COMPUTE", &["0"], "stability"),
    // Engine 1.0.1: the translator's exact passes (their shaders prepared apart) and the levers for 8 GB cards.
    x101("SUSPECT_SHADER_PACK_101", &["1"], "fps"),
    x101("SUSPECT_STREAM_BUDGET_FIFTHS", &["1"], "vram"),
    x101("SUSPECT_COMPACT_TIGHT", &["1"], "vram"),
    x101("SUSPECT_KEPT_MIPS_TIGHT", &["1"], "vram"),
    x101("SUSPECT_UPLOAD_SPARES_TWO", &["1"], "vram"),
    x101("SUSPECT_DSTORAGE_FEW_WORKERS", &["1"], "vram"),
    x101("SUSPECT_DSTORAGE_IO_HINT", &["1"], "vram"),
];

pub fn experiment_ok(key: &str, value: &str) -> bool {
    EXPERIMENTS.iter().any(|e| e.key == key && e.values.contains(&value))
}

/// The prefix engines before 1.1 read their switches with (renamed `SUSPECT_` in 1.1).
const FORMER_PREFIX: &str = concat!("BOG", "DY_");

/// Whether an engine of `version` reads its switches as `SUSPECT_*` (1.1 and later). An older
/// engine is still started, with the same switches under their former names.
pub fn names_switches_suspect(version: &str) -> bool {
    version_key(version) >= version_key("1.1.0-beta")
}

/// A switch's name for an engine before 1.1: `SUSPECT_X` becomes its former name.
pub fn former_name(key: &str) -> String {
    key.strip_prefix("SUSPECT_").map_or_else(|| key.to_string(), |rest| format!("{FORMER_PREFIX}{rest}"))
}

/// A switch saved by a launcher before 1.1 under its current name (`SUSPECT_X`).
pub fn current_name(key: &str) -> String {
    key.strip_prefix(FORMER_PREFIX)
        .or_else(|| key.strip_prefix("VODKA_"))
        .map_or_else(|| key.to_string(), |rest| format!("SUSPECT_{rest}"))
}

/// Whether an engine of `version` is given `key`: anything but an experiment newer than it.
pub fn given_to(key: &str, version: &str) -> bool {
    EXPERIMENTS.iter().find(|e| e.key == key).is_none_or(|e| e.since.is_empty() || version_key(version) >= version_key(e.since))
}

/// The performance profiles: named sets of the engine 1.0.1 experiments, chosen on the performance page
/// (they set those experiments and no other) or compared on the benchmark page. "current" is none of
/// them, the default: the engine's own settings, with every CPU optimisation it has on.
pub const PROFILES: &[(&str, &[(&str, &str)])] = &[
    ("current", &[]),
    ("shader_pack", &[("SUSPECT_SHADER_PACK_101", "1")]),
    ("vram8", VRAM8),
    (
        "max",
        &[
            ("SUSPECT_SHADER_PACK_101", "1"),
            ("SUSPECT_STREAM_BUDGET_FIFTHS", "1"),
            ("SUSPECT_COMPACT_TIGHT", "1"),
            ("SUSPECT_KEPT_MIPS_TIGHT", "1"),
            ("SUSPECT_UPLOAD_SPARES_TWO", "1"),
            ("SUSPECT_DSTORAGE_FEW_WORKERS", "1"),
            ("SUSPECT_DSTORAGE_IO_HINT", "1"),
        ],
    ),
];

/// The six levers for 8 GB cards.
const VRAM8: &[(&str, &str)] = &[
    ("SUSPECT_STREAM_BUDGET_FIFTHS", "1"),
    ("SUSPECT_COMPACT_TIGHT", "1"),
    ("SUSPECT_KEPT_MIPS_TIGHT", "1"),
    ("SUSPECT_UPLOAD_SPARES_TWO", "1"),
    ("SUSPECT_DSTORAGE_FEW_WORKERS", "1"),
    ("SUSPECT_DSTORAGE_IO_HINT", "1"),
];

/// Switches that change what the shaders are translated into (the engine's `bogdy_shader::SWITCHES`, the
/// same list): set, the engine prepares its own pipelines, so the launcher prepares them before the game
/// (a benchmark run included) and not on the loading screen.
const TRANSLATION_SWITCHES: &[&str] = &[
    "SUSPECT_ABI_WIDE_LOADS",
    "SUSPECT_ADA_FEEDBACK",
    "SUSPECT_BINDLESS_WIDE",
    "SUSPECT_BOUNDED_LOOPS",
    "SUSPECT_BOUNDED_ROOT_BYTES",
    "SUSPECT_BUNDLE_TABLE_SRVS",
    "SUSPECT_BVH_FENCES",
    "SUSPECT_CLASSIFIER_UINT",
    "SUSPECT_CMP_SAMPLER_FIX",
    "SUSPECT_COHERENT_VIEWS",
    "SUSPECT_EARLY_DEPTH_RECOVER",
    "SUSPECT_EXACT_VIEW_ID",
    "SUSPECT_EXEC_CLEANUP",
    "SUSPECT_EXEC_EDGES",
    "SUSPECT_F16_NATIVE",
    "SUSPECT_FORWARD_RAW_LANES",
    "SUSPECT_GFX_REG_OPT",
    "SUSPECT_HALF_INDEX",
    "SUSPECT_HEAP_FIRST_LANE",
    "SUSPECT_INPUT_CASTS",
    "SUSPECT_INTERP_HIGH_HALF",
    "SUSPECT_JOINED_TABLES",
    "SUSPECT_JOIN_EDGES",
    "SUSPECT_LDS_JOIN",
    "SUSPECT_LIGHTING_GATES",
    "SUSPECT_LOCAL_INPUTS",
    "SUSPECT_LOCAL_LANE_READS",
    "SUSPECT_LOOP_EXIT",
    "SUSPECT_LOOP_LIGHTING_GATES",
    "SUSPECT_LOOP_REPORT",
    "SUSPECT_LOOP_SHAPE",
    "SUSPECT_LOOP_SHAPE_DEMOTE",
    "SUSPECT_LOOP_SHAPE_OFF",
    "SUSPECT_MATERIAL_READS",
    "SUSPECT_MESH_EDGE_FLAGS",
    "SUSPECT_MESH_EXACT",
    "SUSPECT_MESH_FOLD",
    "SUSPECT_MESH_THREAD_BOUNDS",
    "SUSPECT_NEXTGEN_CODEGEN",
    "SUSPECT_NO_LIVE_QUADS",
    "SUSPECT_PACKED_SHIFTS",
    "SUSPECT_PAIRED_SHADOWS",
    "SUSPECT_PINGPONG_EXCHANGE",
    "SUSPECT_PIXEL_WAVE_SKIP",
    "SUSPECT_PLAIN_INTS",
    "SUSPECT_PROMOTED_CBV_SHIFT",
    "SUSPECT_PROMOTE_BINDINGS",
    "SUSPECT_PROMOTE_CBVS",
    "SUSPECT_PROMOTE_SAMPLERS",
    "SUSPECT_PROMOTE_SRVS",
    "SUSPECT_PROMOTE_TABLE_SRVS",
    "SUSPECT_PROMOTE_TABLE_UAVS",
    "SUSPECT_REMATERIALIZE",
    "SUSPECT_ROOT_BUDGET_GUARD",
    "SUSPECT_SCHED_LOADS",
    "SUSPECT_SHADER_D2",
    "SUSPECT_SHADER_LOOP_LIMIT",
    "SUSPECT_SHADER_OPT",
    "SUSPECT_SHADER_PACK_101",
    "SUSPECT_SHADER_SINK_LCA",
    "SUSPECT_SHADOW_CS_RELIEF",
    "SUSPECT_SMEM_VEC",
    "SUSPECT_STAGE_WEIGHTS",
    "SUSPECT_UNIFIED_ABI_PLANNER",
    "SUSPECT_UNIFORM_FIRST_LANE",
    "SUSPECT_WAVE32_INTRINSICS",
    "SUSPECT_WAVE_FAST_SKIP",
    "SUSPECT_WAVE_UNIFORM_OPT",
    "SUSPECT_WHOLE_WAVES_101",
];

// ---- the start's environment ----

/// What a start differs in from the player's settings.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// Gentler values for this run only, after a crash.
    pub safe: bool,
    /// Switches of a benchmark or the command line, over everything else.
    pub set: BTreeMap<String, String>,
    /// Another cache folder (a cold-cache measurement).
    pub cache: Option<PathBuf>,
    /// Frame generation held off: what is measured is the game's own frames.
    pub real_frames: bool,
    /// What the session is noted under ("" for a normal one).
    pub label: String,
    /// A benchmark run: the SHA-256 its engine's executable must have, the build its plan
    /// was fixed to ([`crate::bench::pin`]); "" for any other start. With it the version
    /// is the chosen tag or none, the executable is read again before the start, and the
    /// session is noted with what was read.
    pub exe_sha256: String,
}

#[derive(Clone, Debug, Default)]
pub struct Start {
    pub root: PathBuf,
    pub exe: PathBuf,
    pub tag: String,
    pub exe_sha256: String,
    pub console: &'static str,
    pub picture: String,
    pub env: BTreeMap<String, String>,
    pub args: Vec<String>,
    pub cache: PathBuf,
    /// The choices a session is noted with (no folders).
    pub settings: BTreeMap<String, String>,
    /// An engine before 1.1: [`spawn`] gives it `env` under the switches' former names.
    pub former_names: bool,
    /// The Proton build on Linux, empty on Windows: another build makes other pipelines.
    pub runtime: String,
    /// The NVIDIA driver on Linux, empty on Windows: vkd3d-proton keeps pipelines per driver.
    pub driver: String,
}

impl Start {
    /// A switch's name as this start's engine reads it.
    pub fn name_for_engine(&self, key: &str) -> String {
        if self.former_names { former_name(key) } else { key.to_string() }
    }
}

pub fn ini_path(home: &Home) -> PathBuf {
    home.data().join(TITLE).join("settings.ini")
}

/// A value of the game menu's settings file.
pub fn saved_setting(ini: &str, key: &str) -> Option<String> {
    ini.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim() == key)
        .filter_map(|(_, v)| v.trim().split([';', '#']).next().map(|v| v.split_whitespace().next().unwrap_or("").to_string()))
        .filter(|v| !v.is_empty())
        .next_back()
}

/// The console and output size a picture profile plays at (`None` size: the title's own).
pub fn picture_of(name: &str) -> Option<(&'static str, Option<&'static str>)> {
    match crate::options::picture_name(name) {
        "series-s-upscaled" | "series-s" => Some(("series-s", None)),
        "1080p-to-1440p" | "1080p-upscaled" | "native-1440p" => Some(("series-x", Some("2560x1440"))),
        "series-x" => Some(("series-x", None)),
        _ => None,
    }
}

fn size_ok(v: &str) -> bool {
    v.split_once('x').is_some_and(|(w, h)| [w, h].iter().all(|n| (3..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())))
}

/// The output size of a start, and whether it is the player's own pick: the launcher's choice, a
/// size picked in the game menu, the picture profile's, the settings file's.
pub fn output_size(chosen: Option<&str>, picture: &str, ini: &str) -> Option<(String, bool)> {
    if let Some(v) = chosen {
        return Some((v.into(), true));
    }
    let mode = picture_of(picture);
    let saved = saved_setting(ini, "resolution").filter(|v| size_ok(v));
    let picked = match (&saved, saved_setting(ini, "resolution_picked")) {
        (Some(_), Some(note)) => crate::options::picture_name(&note) == if mode.is_some() { crate::options::picture_name(picture) } else { "f10" },
        _ => false,
    };
    let size = if picked { saved } else { mode.map_or(saved, |m| m.1.map(str::to_string)) };
    size.map(|s| (s, picked))
}

/// The picture profile a start plays with: the one chosen here, else the game file's.
fn shown_picture(cfg: &Config, ini: &str) -> String {
    let picture = if crate::options::PICTURES.contains(&cfg.picture.as_str()) { cfg.picture.clone() } else { String::new() };
    if picture.is_empty() {
        saved_setting(ini, "picture_mode").unwrap_or_default()
    } else {
        picture
    }
}

/// AMD's FidelityFX runtime is in the engine `version` (`fsr\`, where `SUSPECT_FSR_PATH` points): what
/// generates the frames, at 2x, where NVIDIA's generation is not there.
pub fn fsr_runtime(version: &Path) -> bool {
    version.join("fsr").join("amd_fidelityfx_loader_dx12.dll").is_file()
}

/// The output size the next start uses and whether it is the player's own pick, as [`plan`] puts it.
pub fn start_size(home: &Home, cfg: &Config) -> Option<(String, bool)> {
    let ini = std::fs::read_to_string(ini_path(home)).unwrap_or_default();
    let chosen = cfg.options.get(crate::options::RESOLUTION).filter(|v| crate::options::known(crate::options::RESOLUTION, v));
    output_size(chosen.map(String::as_str), &shown_picture(cfg, &ini), &ini)
}

/// The values of one gentle run: nothing of them is written to the player's settings.
const SAFE_ROWS: [(&str, &str); 6] =
    [("frame_generation", "off"), ("upscaler_mode", "performance"), ("ray_tracing", "off"), ("ray_reconstruction", "off"), ("texture_detail", "1 level down"), ("reflex", "off")];

/// Puts this start together. Nothing is written and nothing started.
pub fn plan(home: &Home, cfg: &Config, pc: &Pc, extra: &Extra) -> Result<Start, String> {
    let mut version = chosen(home, cfg).ok_or("no_engine")?;
    if !extra.exe_sha256.is_empty() {
        // A benchmark run: exactly the build its plan was fixed to, never the newest instead.
        if version.tag != cfg.selected {
            return Err("bench_engine_missing".into());
        }
        let read = crate::update::sha256_file(&home.versions().join(&version.tag).join(ENGINE_EXE))?;
        if !read.eq_ignore_ascii_case(&extra.exe_sha256) {
            return Err("bench_engine_changed".into());
        }
        version.exe_sha256 = read;
    }
    if !cfg.game_ok() {
        return Err("no_game".into());
    }
    let root = home.versions().join(&version.tag);
    let cache = extra.cache.clone().unwrap_or_else(|| home.cache());
    let ini = std::fs::read_to_string(ini_path(home)).unwrap_or_default();
    let mut env = BTreeMap::new();
    let mut settings = BTreeMap::new();
    let mut set = |k: &str, v: String| {
        env.insert(k.to_string(), v);
    };
    set("SUSPECT_CACHE_DIR", home::engine_path(&cache));
    set("SUSPECT_DATA_DIR", home::engine_path(&home.data()));
    set("SUSPECT_GAME_DIR", home::engine_path(Path::new(cfg.game_dir.trim_end_matches('\\'))));
    set("SUSPECT_FSR_PATH", home::engine_path(&root.join("fsr")));
    set("SUSPECT_STREAMLINE_DIR", home::engine_path(&root.join("streamline")));
    set("SUSPECT_DLSS_PATH", home::engine_path(&root.join("dlss")));
    // With the player's data: beside the program it would go with each version.
    set("SUSPECT_MNK_BINDINGS", home::engine_path(&home.data().join("bindings.ini")));
    // No SUSPECT_PROMPTS: with it the engine never used the icons chosen in F10 (bindings.ini).
    set("SUSPECT_PRELOAD_THREADS", "max".into());
    // The engine takes the NVIDIA card of its own accord; with two of them, the one picked here.
    if let Some(card) = pc.card.as_ref().filter(|_| pc.others.iter().any(|o| o.vendor == crate::gpu::NVIDIA)) {
        set("SUSPECT_ADAPTER", card.name.clone());
    }

    let picture = if crate::options::PICTURES.contains(&cfg.picture.as_str()) { cfg.picture.clone() } else { String::new() };
    if !picture.is_empty() {
        set("VICTORY_PICTURE_MODE", picture.clone());
        settings.insert("picture".into(), picture.clone());
    }
    let shown = shown_picture(cfg, &ini);
    let console = picture_of(&shown).map_or("series-s", |p| p.0);

    let (size, rows) = crate::options::plan(&cfg.options, &pc.features);
    for (k, v) in &cfg.options {
        if crate::options::known(k, v) {
            settings.insert(k.clone(), v.clone());
        }
    }
    if let Some((v, picked)) = output_size(size.as_deref(), &shown, &ini) {
        settings.insert("output".into(), v.clone());
        set("SUSPECT_RESOLUTION", v);
        set("VICTORY_RESOLUTION_SOURCE", if picked { "picked" } else { "default" }.into());
    }
    // The choice made here, else the game file's (left at default: auto). Read by the engine before
    // anything else, to patch the title for its picture's shape. Not `SUSPECT_ULTRAWIDE`, which would
    // fix the row in the game menu: the choice goes in `VICTORY_F10_START` too, so a change in the
    // menu comes back here (`agree.rs`).
    let ultrawide = crate::options::ULTRAWIDE;
    let wide = cfg.options.get(ultrawide).filter(|v| crate::options::known(ultrawide, v)).cloned();
    let wide = wide.or_else(|| saved_setting(&ini, ultrawide).filter(|v| matches!(v.as_str(), "on" | "off")));
    set("VICTORY_ULTRAWIDE", wide.unwrap_or_else(|| "auto".into()));
    // Add-ons whose own package is in the player's game files (`addons.rs`); no licence is checked.
    let addons = crate::addons::look(Path::new(&cfg.game_dir));
    if let Some(ids) = crate::addons::owned(&addons) {
        settings.insert("addons".into(), ids.clone());
        set("SUSPECT_OWNED", ids);
    }
    // The player's own MFG Unlocker, only while it is still a `.dll` file that is there
    // (`unlocker.rs`), and not in a gentle run, which generates nothing. The session notes that it
    // was on, not where it is.
    if let Some(dll) = crate::unlocker::usable(&cfg.mfg_unlocker).ok().filter(|_| !extra.safe) {
        settings.insert("mfg_unlocker".into(), "on".into());
        set(crate::unlocker::ENV, home::engine_path(&dll));
    }

    let mut rows: Vec<String> = rows.map(|r| r.split(';').map(str::to_string).collect()).unwrap_or_default();
    // After the player's own choice of the row, which still goes: the engine takes the last one, and
    // notes against the other what the player changes in the game menu meanwhile (`agree.rs`).
    let mut fix = |k: &str, v: &str, settings: &mut BTreeMap<String, String>| {
        rows.push(format!("!{k}={v}"));
        settings.insert(k.into(), v.into());
    };
    if extra.safe {
        for (k, v) in SAFE_ROWS {
            fix(k, v, &mut settings);
        }
    } else if extra.real_frames {
        fix("frame_generation", "off", &mut settings);
    }
    if !rows.is_empty() {
        set("VICTORY_F10_START", rows.join(";"));
    }
    set("VICTORY_SKIP_INTRO", if cfg.skip_intro { "1" } else { "0" }.into());
    if extra.safe {
        set("SUSPECT_NO_MODS", "1".into());
    } else {
        // Always, with or without mods: the engine's list of ready pipelines is named after its variables, so one
        // that came and went would make it go through all of them again.
        set("SUSPECT_MODS_DIR", home::engine_path(&home.mods()));
        if let Some(mods) = crate::mods::noted(home) {
            settings.insert("mods".into(), mods);
        }
    }

    let memory = crate::vram::plan(&cfg.vram);
    settings.insert("vram_profile".into(), cfg.vram.profile.clone());
    for (k, v) in memory.env {
        set(&k, v);
    }
    for (k, v) in cfg.experiments.iter().filter(|(k, v)| !extra.safe && experiment_ok(k, v) && given_to(k, &version.version)) {
        settings.insert(k.clone(), v.clone());
        set(k, v.clone());
    }
    if extra.safe {
        // One thing less that differs from the plainest path of the driver.
        set("SUSPECT_ASYNC_COMPUTE", "0".into());
        set("SUSPECT_NV_VRAM_GUARD", "1".into());
        settings.insert("safe".into(), "1".into());
    }
    // An empty value takes the switch out of this run (a benchmark side that is not given a profile the
    // player chose): unset, not "0", which would be another set of variables and another preparation.
    let mut unset = Vec::new();
    // A benchmark plan saved by an earlier launcher names the switches the way engines before 1.1 did.
    let renamed: Vec<(String, String)> = extra.set.iter().map(|(k, v)| (current_name(k), v.clone())).collect();
    for (k, v) in &renamed {
        if (k.starts_with("SUSPECT_") || k.starts_with("VICTORY_")) && !v.chars().any(char::is_control) && given_to(k, &version.version) {
            if v.is_empty() {
                unset.push(k);
                continue;
            }
            settings.insert(k.clone(), v.clone());
            set(k, v.clone());
        }
    }
    for k in unset {
        env.remove(k);
        settings.remove(k);
    }

    let mut args = vec!["run".into(), home::engine_path(&Path::new(&cfg.game_dir).join(GAME_EXE)), "--execute".into(), "--console".into(), console.into()];
    args.extend(memory.args);
    args.push("--".into());
    if cfg.skip_intro {
        args.push("-skipToIIS".into());
    }
    let former_names = !names_switches_suspect(&version.version);
    Ok(Start { exe: root.join(ENGINE_EXE), root, tag: version.tag, exe_sha256: version.exe_sha256, console, picture: shown, env, args, cache, settings, former_names, runtime: String::new(), driver: String::new() })
}

/// The first start's game settings (the version's `default-settings.ini`), never over a file that is there.
fn first_settings(home: &Home, root: &Path, pc: &Pc) -> Result<(), String> {
    let ini = ini_path(home);
    let from = root.join("default-settings.ini");
    if ini.exists() || !from.is_file() {
        return Ok(());
    }
    let mut text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
    if pc.height > 1080 {
        text = text.replace("\nresolution = 1920x1080", "\nresolution = 2560x1440");
    }
    home::write_atomic(&ini, text.as_bytes())
}

// ---- running ----

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// "preparing", "running", "ended", "failed" or "cancelled".
    pub state: &'static str,
    /// "proton", "scanning", "translating" or "making" while preparing.
    pub stage: &'static str,
    pub done: u64,
    pub total: u64,
    pub eta_s: Option<u64>,
    pub message: String,
}

static CHILD: Mutex<Option<u32>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Held while something of ours runs; one at a time.
struct Busy;
impl Busy {
    fn take() -> Result<Busy, String> {
        (!BUSY.swap(true, Ordering::SeqCst)).then_some(Busy).ok_or_else(|| "busy".into())
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
        *CHILD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub fn busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

/// Ends a preparation (never the game).
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// The names of the running programs, lower case.
#[cfg(windows)]
fn processes() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    // SAFETY: a snapshot handle of ours, closed at the end, and our own entry with its size set.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let end = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push(String::from_utf16_lossy(&e.szExeFile[..end]).to_ascii_lowercase());
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(target_os = "linux")]
fn processes() -> Vec<String> {
    crate::linux::processes()
}

/// "" when nothing runs, "suspect" for this engine, "other" for another edition's game.
pub fn running_game() -> &'static str {
    running_of(&processes())
}

pub fn running_of(all: &[String]) -> &'static str {
    if all.iter().any(|p| p == ENGINE_EXE) {
        "suspect"
    } else if all.iter().any(|p| p == "victory-amd.exe" || p == GAME_EXE) {
        "other"
    } else {
        ""
    }
}

#[cfg(windows)]
fn engine_command(start: &Start, args: &[String]) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(&start.exe);
    c.args(args).creation_flags(CREATE_NO_WINDOW);
    c
}

#[cfg(target_os = "linux")]
fn engine_command(start: &Start, args: &[String]) -> Command {
    engine_command_in(start, args, crate::linux::scope())
}

/// `umu-run`, in a systemd scope of its own when there is one: a memory kill (`systemd-oomd`) then
/// takes the game alone, not the launcher or the compositor that shares its cgroup.
#[cfg(target_os = "linux")]
fn engine_command_in(start: &Start, args: &[String], scope: Option<String>) -> Command {
    let mut c = match scope {
        Some(unit) => {
            let mut c = Command::new("systemd-run");
            c.args(crate::platform::scope_args(&unit)).arg("umu-run");
            c
        }
        None => Command::new("umu-run"),
    };
    c.arg(home::engine_path(&start.exe)).args(args);
    c
}

/// Where a run's standard error goes: the engine's log on Windows, Proton's own log on Linux.
#[cfg(windows)]
pub fn stderr_log(log: &Path) -> PathBuf {
    log.to_path_buf()
}

#[cfg(target_os = "linux")]
pub fn stderr_log(log: &Path) -> PathBuf {
    with_end(log, ".proton.log")
}

fn spawn(start: &Start, args: &[String], log: &Path, more: &[(&str, String)]) -> Result<Child, String> {
    let file = |p: PathBuf| std::fs::File::create(p).map_err(|e| format!("log: {e}"));
    let mut c = engine_command(start, args);
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy().to_ascii_uppercase();
        if name.starts_with("SUSPECT_") || name.starts_with(FORMER_PREFIX) || name.starts_with("VICTORY_") {
            c.env_remove(&k);
        }
    }
    c.current_dir(&start.root)
        .envs(start.env.iter().map(|(k, v)| (start.name_for_engine(k), v)))
        .envs(more.iter().map(|(k, v)| (start.name_for_engine(k), v.as_str())))
        .stdin(Stdio::null())
        .stdout(file(with_end(log, ".stdout.log"))?)
        .stderr(file(stderr_log(log))?);
    #[cfg(target_os = "linux")]
    {
        // The engine writes its log through Wine. An empty one keeps a start that failed in the reports.
        file(log.to_path_buf())?;
        c.env(start.name_for_engine("SUSPECT_LOG_FILE"), home::engine_path(log));
    }
    let child = c.spawn().map_err(|e| format!("{ENGINE_EXE}: {e}"))?;
    *CHILD.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
    Ok(child)
}

/// Whether NVIDIA's driver profile has the engine's value, asked of the engine itself, which only
/// reads it. None when it cannot say: no NVIDIA driver settings, or an engine without `--check`.
#[cfg(windows)]
pub fn driver_profile_set(exe: &Path) -> Option<bool> {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(exe);
    c.args(["nvprofile", "--check"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    let mut child = c.spawn().ok()?;
    for _ in 0..100 {
        if let Some(end) = child.try_wait().ok()? {
            return profile_answer(end.code());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

#[cfg(target_os = "linux")]
pub fn driver_profile_set(_exe: &Path) -> Option<bool> {
    None
}

#[cfg_attr(not(windows), allow(dead_code))]
fn profile_answer(code: Option<i32>) -> Option<bool> {
    match code {
        Some(0) => Some(true),
        Some(4) => Some(false),
        _ => None,
    }
}

/// `<log><end>`: the files beside a run's log.
pub fn with_end(log: &Path, end: &str) -> PathBuf {
    let mut name = log.as_os_str().to_os_string();
    name.push(end);
    name.into()
}

fn log_name(end: &str) -> String {
    use std::sync::atomic::AtomicU32;
    static N: AtomicU32 = AtomicU32::new(0);
    let now = std::time::SystemTime::now();
    let ms = now.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
    let id = (std::process::id() << 8) ^ N.fetch_add(1, Ordering::Relaxed) ^ ms.rotate_left(20);
    format!("{}-{ms:03}-{id:08x}-{end}", crate::storage::stamp(now))
}

/// What a log of [`log_name`] has beside it ([`with_end`]).
const BESIDE: [&str; 5] = [".stdout.log", ".proton.log", ".launch.json", ".exit.json", ".frames.txt"];

/// The log a file of `logs` is or is beside, for the names [`log_name`] gives only.
pub fn log_of(file: &str) -> Option<&str> {
    const SHAPE: &[u8; 29] = b"00000000-000000-000-ffffffff-";
    let head = file.as_bytes().get(..SHAPE.len())?;
    if !head.iter().zip(SHAPE).all(|(&b, &s)| match s {
        b'0' => b.is_ascii_digit(),
        b'f' => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        _ => b == s,
    }) {
        return None;
    }
    let end = ["runtime.log", "prepare.log"].into_iter().find(|e| file[SHAPE.len()..].starts_with(e))?;
    let (log, beside) = file.split_at(SHAPE.len() + end.len());
    (beside.is_empty() || BESIDE.contains(&beside)).then_some(log)
}

/// The preparation's progress in one line of its output.
pub fn progress_of(line: &str) -> Option<(&'static str, u64, u64)> {
    let line = line.trim();
    if let Some(scan) = line.strip_prefix("containers   scanning for shaders (files scanned: ") {
        return Some(("scanning", scan.split_once(',')?.0.trim().parse().ok()?, 0));
    }
    let (stage, done, total) = if let Some(count) = line.strip_prefix("PROGRESS ") {
        let (d, t) = count.trim().split_once('/')?;
        ("translating", d.trim().parse().ok()?, t.trim().parse().ok()?)
    } else {
        let (d, t) = line.strip_prefix("prepare")?.trim_start().split_once(" / ")?;
        ("making", d.trim().parse::<u64>().ok()?, t.trim().strip_suffix("made")?.trim().parse::<u64>().ok()?)
    };
    (total > 0 && done <= total).then_some((stage, done, total))
}

const MARKS: &str = "suspect-prepared.json";

/// What a preparation is for: the program and the switches that change what it makes.
pub fn prepare_key(start: &Start) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(start.exe_sha256.as_bytes());
    h.update(start.console.as_bytes());
    for (k, v) in &start.env {
        let v = match k.as_str() {
            "VICTORY_F10_START" => crate::options::prepared_part(v),
            "SUSPECT_GAME_DIR" | "SUSPECT_RESOLUTION" | "SUSPECT_ASYNC_COMPUTE" | "PROTON_VKD3D_DESCRIPTOR_HEAP" | "VKD3D_CONFIG" => v.clone(),
            k if TRANSLATION_SWITCHES.contains(&k) => v.clone(),
            _ => continue,
        };
        if v.is_empty() {
            continue;
        }
        h.update(format!("\n{}={v}", start.name_for_engine(k)).as_bytes());
    }
    if !start.runtime.is_empty() {
        h.update(format!("\nruntime={}", start.runtime).as_bytes());
    }
    if !start.driver.is_empty() {
        h.update(format!("\ndriver={}", start.driver).as_bytes());
    }
    hex::encode(h.finalize())[..32].to_string()
}

fn marks(cache: &Path) -> BTreeMap<String, u64> {
    std::fs::read(cache.join(MARKS)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Forgets the preparations of these keys: what they made is gone.
pub fn unmark(cache: &Path, keys: &[String]) -> Result<(), String> {
    let mut m = marks(cache);
    let before = m.len();
    m.retain(|k, _| !keys.contains(k));
    if m.len() == before {
        return Ok(());
    }
    home::write_atomic(&cache.join(MARKS), serde_json::to_string(&m).map_err(|e| e.to_string())?.as_bytes())
}

pub fn prepared(start: &Start) -> bool {
    marks(&start.cache).contains_key(&prepare_key(start))
}

/// Notes the pipeline folder a run used, by the engine's log (`pipelines.rs`).
fn note_host(start: &Start, log: &Path) {
    if let Some(folder) = crate::pipelines::host_in_log(log) {
        let _ = crate::pipelines::note_used(&start.cache, &folder, &prepare_key(start), home::now());
    }
}

/// Makes the shaders and pipelines before the game. Blocking; `say` gets the progress.
pub fn prepare(home: &Home, start: &Start, say: &dyn Fn(Progress)) -> Result<(), String> {
    let _busy = Busy::take()?;
    let done = prepare_inner(home, start, say);
    crate::pipelines::remove_stale(&start.cache, home::now());
    done
}

fn prepare_inner(home: &Home, start: &Start, say: &dyn Fn(Progress)) -> Result<(), String> {
    CANCEL.store(false, Ordering::SeqCst);
    for dir in [home.logs(), home.data(), start.cache.clone()] {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let log = home.logs().join(log_name("prepare.log"));
    // Under Proton the engine prints nothing while umu fetches Steam's runtime and Proton makes its prefix.
    let mut starting = cfg!(target_os = "linux");
    say(Progress { state: "preparing", stage: if starting { "proton" } else { "scanning" }, ..Progress::default() });
    let mut child = spawn(start, &["prepare".to_string()], &log, &[])?;
    let out = with_end(&log, ".stdout.log");
    let (mut read, mut origin, mut last) = (0u64, None::<(&str, u64, std::time::Instant)>, ("", 0, 0));
    let status = loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let lines = new_lines(&out, &mut read);
        if starting && !lines.is_empty() {
            starting = false;
            say(Progress { state: "preparing", stage: "scanning", ..Progress::default() });
        }
        for line in lines {
            let Some(now) = progress_of(&line) else { continue };
            if now == last {
                continue;
            }
            last = now;
            let (stage, done, total) = now;
            let (_, first, since) = *origin.get_or_insert((stage, done, std::time::Instant::now()));
            if origin.is_some_and(|o| o.0 != stage) {
                origin = Some((stage, done, std::time::Instant::now()));
            }
            let spent = since.elapsed().as_secs_f64();
            let eta_s = (total > done && done > first && spent > 5.0).then(|| (spent / (done - first) as f64 * (total - done) as f64) as u64);
            say(Progress { state: "preparing", stage, done, total, eta_s, message: String::new() });
        }
        if CANCEL.swap(false, Ordering::SeqCst) {
            #[cfg(target_os = "linux")]
            crate::linux::stop_prepare(&mut child);
            let _ = child.kill();
            let _ = child.wait();
            #[cfg(target_os = "linux")]
            crate::linux::drop_engine_lines(&stderr_log(&log));
            return Err("cancelled".into());
        }
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
    };
    note_host(start, &log);
    #[cfg(target_os = "linux")]
    crate::linux::drop_engine_lines(&stderr_log(&log));
    if !status.success() {
        return Err(format!("prepare_failed:{:#010x}", status.code().unwrap_or(-1)));
    }
    mark_prepared(start)
}

pub(crate) fn mark_prepared(start: &Start) -> Result<(), String> {
    let mut m = marks(&start.cache);
    m.insert(prepare_key(start), home::now());
    home::write_atomic(&start.cache.join(MARKS), serde_json::to_string(&m).map_err(|e| e.to_string())?.as_bytes())
}

/// The whole lines a growing file gained since `read`.
fn new_lines(path: &Path, read: &mut u64) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return Vec::new() };
    let mut bytes = Vec::new();
    if f.seek(SeekFrom::Start(*read)).is_err() || f.take(4 << 20).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let Some(end) = bytes.iter().rposition(|&b| b == b'\n' || b == b'\r') else { return Vec::new() };
    *read += end as u64 + 1;
    String::from_utf8_lossy(&bytes[..end]).split(['\n', '\r']).filter(|l| !l.trim().is_empty()).map(str::to_string).collect()
}

const DRED_NEXT: &str = "gpu-hang-dred-next.txt";
const HANG_MARKS: [&str; 3] = ["host GPU device removed", "DXGI_ERROR_DEVICE_HUNG", "stall: no frame begun"];
/// Ctrl+C or the console closed: the player ended it.
const CLOSED: u32 = 0xC000_013A;

/// A finished run: its log, its exit code and the frame times file (when measured).
#[derive(Debug, Clone)]
pub struct Ended {
    pub log: PathBuf,
    pub code: u32,
    pub frames: Option<PathBuf>,
    pub dred: bool,
    /// Seconds since 1970 when the game started, after any preparation.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub started: u64,
}

/// Prepares when needed, then plays until the game closes. Blocking.
pub fn play(home: &Home, cfg: &Config, pc: &Pc, start: &Start, say: &dyn Fn(Progress)) -> Result<Ended, String> {
    let _busy = Busy::take()?;
    if running_game() == "suspect" {
        return Err("running".into());
    }
    crate::sessions::prune_logs(home);
    let saves = crate::saves::places(&home.root);
    crate::saves::backup_before_version(&saves, &start.tag, home::now())?;
    first_settings(home, &start.root, pc)?;
    if !prepared(start) {
        match prepare_inner(home, start, say) {
            Ok(()) => {}
            // The game makes what is missing itself, only slower: a failed preparation does not stop it.
            Err(e) if e.starts_with("prepare_failed") => {}
            Err(e) => return Err(e),
        }
    }
    let log = home.logs().join(log_name("runtime.log"));
    std::fs::create_dir_all(home.logs()).map_err(|e| e.to_string())?;
    let mut more = Vec::new();
    let marker = home.logs().join(DRED_NEXT);
    let dred = cfg.dred || marker.is_file();
    if dred {
        more.push(("SUSPECT_D3D12_DRED", "1".to_string()));
        let _ = std::fs::remove_file(&marker);
    }
    let frames = cfg.measure.then(|| with_end(&log, ".frames.txt"));
    if let Some(f) = &frames {
        more.push(("SUSPECT_FRAME_TIMES", home::engine_path(f)));
    }
    home::write_atomic(&with_end(&log, ".launch.json"), launch_note(start).to_string().as_bytes())?;
    let started = home::now();
    let mut child = spawn(start, &start.args, &log, &more)?;
    say(Progress { state: "running", ..Progress::default() });
    let status = child.wait().map_err(|e| e.to_string())?;
    let code = status.code().unwrap_or(-1) as u32;
    let note = serde_json::json!({ "ExitCode": code as i32, "ExitCodeHex": format!("0x{code:08X}"), "Ended": home::now() });
    let _ = home::write_atomic(&with_end(&log, ".exit.json"), note.to_string().as_bytes());
    if code != 0 && code != CLOSED && hung(&log) {
        let _ = std::fs::write(&marker, log.file_name().unwrap_or_default().to_string_lossy().as_bytes());
    }
    note_host(start, &log);
    #[cfg(target_os = "linux")]
    crate::linux::drop_engine_lines(&stderr_log(&log));
    crate::pipelines::remove_stale(&start.cache, home::now());
    Ok(Ended { log, code, frames: frames.filter(|f| f.is_file()), dred, started })
}

/// What a run is started with, noted beside its log.
fn launch_note(start: &Start) -> serde_json::Value {
    let mut note = serde_json::json!({ "Engine": "suspect", "Version": start.tag, "Console": start.console, "Picture": start.picture, "Settings": start.settings });
    if !start.runtime.is_empty() {
        note["Proton"] = start.runtime.clone().into();
    }
    if !start.driver.is_empty() {
        note["Driver"] = start.driver.clone().into();
    }
    note
}

pub fn hung(log: &Path) -> bool {
    crate::report::end_of(log).is_some_and(|t| HANG_MARKS.iter().any(|m| t.contains(m)))
}

/// "clean", "closed" (the player's own), "gpu" (the device was lost), "crash" or "error".
pub fn outcome(code: u32, device_lost: bool) -> &'static str {
    outcome_of(code, device_lost, cfg!(target_os = "linux"))
}

/// `one_byte`: Proton passes on only the low byte of the engine's exit code.
pub fn outcome_of(code: u32, device_lost: bool, one_byte: bool) -> &'static str {
    const CRASHES: [u32; 8] = [0xC000_0005, 0xC000_0006, 0xC000_001D, 0xC000_0025, 0xC000_0094, 0xC000_0096, 0xC000_00FD, 0xC000_0409];
    let low = |c: u32| one_byte && code == c & 0xFF;
    match code {
        0 => "clean",
        _ if code == CLOSED || low(CLOSED) => "closed",
        _ if device_lost => "gpu",
        0x8000_0000.. | 101 => "crash",
        _ if CRASHES.iter().any(|&c| low(c)) => "crash",
        _ => "error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{features, Arch, Card, NVIDIA};
    use crate::home::scratch::Scratch;

    fn pc(arch: Arch) -> Pc {
        let card = Card { name: "NVIDIA GeForce".into(), vendor: NVIDIA, arch, vram_mb: 8018, feature_level_12: true, mesh_shaders: true, ray_tracing: 11, ..Card::default() };
        Pc { features: features(Some(&card), Some(true)), card: Some(card), height: 1080, ..Pc::default() }
    }

    #[test]
    fn should_not_guess_the_driver_profile_of_an_engine_that_cannot_say() {
        // 0 set, 4 not set; 1 not read, 2 an engine without `--check`, 3 no driver settings.
        let said: Vec<_> = (0..5).map(|c| profile_answer(Some(c))).collect();
        assert_eq!(said, [Some(true), None, None, None, Some(false)]);
        assert_eq!(profile_answer(None), None);
        assert_eq!(driver_profile_set(Path::new("no-such-engine.exe")), None);
    }

    fn ready(name: &str) -> (Scratch, Config) {
        let s = Scratch::new(name);
        let (version, game) = (s.0.versions().join("v1.0.0-alpha.1"), s.0.root.join("game"));
        for d in [&version, &game] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(version.join(ENGINE_EXE), "x").unwrap();
        std::fs::write(game.join(GAME_EXE), "x").unwrap();
        let cfg = Config { game_dir: game.display().to_string(), ..Config::default() };
        (s, cfg)
    }

    /// A version folder with an executable of `bytes` and its note, installed at `when`.
    fn add_version(s: &Scratch, tag: &str, bytes: &str, when: u64) {
        let dir = s.0.versions().join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(ENGINE_EXE), bytes).unwrap();
        let version = tag.trim_start_matches('v').to_string();
        note_installed(&dir, &Installed { tag: tag.into(), version, installed: when, ..Installed::default() }).unwrap();
    }

    /// The owner's launcher as found on 2026-12-18: "v1.0.0", the first v1.0.1 build tagged
    /// "v1.0.1", and the second one "v1.0.1-local-283ec7ed" installed after it. A side's
    /// "v1.0.1" is the second (the latest installed, by when, not by the letters of a hash),
    /// "=v1.0.1" the first, and no match is nothing (never the newest of another version).
    #[test]
    fn a_benchmark_side_names_one_installed_build_or_none() {
        let (s, _) = ready("bench-named");
        add_version(&s, "v1.0.0", "old", 50);
        add_version(&s, "v1.0.1", "first", 100);
        add_version(&s, "v1.0.1-local-ffff0000", "between", 150);
        add_version(&s, "v1.0.1-local-283ec7ed", "second", 200);
        add_version(&s, "v1.0.10", "ten", 300);
        assert_eq!(named(&s.0, "v1.0.1").unwrap().tag, "v1.0.1-local-283ec7ed");
        assert_eq!(named(&s.0, "=v1.0.1").unwrap().tag, "v1.0.1");
        assert_eq!(named(&s.0, "v1.0.1-local-ffff0000").unwrap().tag, "v1.0.1-local-ffff0000");
        assert_eq!(named(&s.0, "v1.0.0").unwrap().tag, "v1.0.0");
        assert_eq!(named(&s.0, "v1.0.10").unwrap().tag, "v1.0.10");
        // Any build of that version counts, a pre-release too: the plan shows the tag it fixed.
        assert_eq!(named(&s.0, "v1.0.0-alpha.1").unwrap().tag, "v1.0.0-alpha.1");
        for none in ["v1.0", "v1.0.2", "v2", "", "=", "=v1.0.2"] {
            assert!(named(&s.0, none).is_none(), "{none}");
        }
    }

    /// No SUSPECT_PROMPTS: with it the engine never used the icons chosen in F10 (bindings.ini),
    /// which it is still told where to find.
    #[test]
    fn a_start_leaves_the_icons_to_the_choice_saved_in_f10() {
        let (s, cfg) = ready("prompts");
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        assert!(!start.env.contains_key("SUSPECT_PROMPTS"), "{:?}", start.env.get("SUSPECT_PROMPTS"));
        assert!(start.env["SUSPECT_MNK_BINDINGS"].ends_with("bindings.ini"));
    }

    /// A benchmark run starts exactly the build it was fixed to: the chosen tag or none, and
    /// an executable replaced since is refused; the session is noted with the SHA-256 read.
    #[test]
    fn a_benchmark_run_starts_only_the_build_it_was_fixed_to() {
        let (s, mut cfg) = ready("bench-exact");
        add_version(&s, "v1.0.1-local-283ec7ed", "second", 200);
        let path = s.0.versions().join("v1.0.1-local-283ec7ed").join(ENGINE_EXE);
        let sha = crate::update::sha256_file(&path).unwrap();
        let extra = Extra { exe_sha256: sha.clone(), ..Extra::default() };
        cfg.selected = "v1.0.1-local-283ec7ed".into();
        assert_eq!(plan(&s.0, &cfg, &pc(Arch::Ampere), &extra).unwrap().exe_sha256, sha);
        // The tag is gone: not the newest instead.
        cfg.selected = "v1.0.1".into();
        assert_eq!(plan(&s.0, &cfg, &pc(Arch::Ampere), &extra).unwrap_err(), "bench_engine_missing");
        // The file was replaced under the same tag.
        cfg.selected = "v1.0.1-local-283ec7ed".into();
        std::fs::write(&path, "rebuilt").unwrap();
        assert_eq!(plan(&s.0, &cfg, &pc(Arch::Ampere), &extra).unwrap_err(), "bench_engine_changed");
        // A normal start reads nothing again and keeps the chosen-or-newest rule.
        cfg.selected = "v9".into();
        assert!(plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).is_ok());
    }

    /// The doc plans name "v1.0.1": each side is fixed to the latest such build with its
    /// SHA-256 when the plan is made, a plan whose sides would start one file with one set is
    /// refused, a missing version is refused, and a run that started another file is left out.
    #[test]
    fn a_plan_is_fixed_to_builds_and_a_run_of_another_does_not_count() {
        use crate::bench::{self, Plan, Variant};
        let (s, mut cfg) = ready("bench-pin");
        add_version(&s, "v1.0.0", "old", 50);
        add_version(&s, "v1.0.1-local-ffff0000", "first", 100);
        add_version(&s, "v1.0.1-local-283ec7ed", "second", 200);
        cfg.selected = "v1.0.1-local-ffff0000".into();
        let side = |engine: &str, set: &[(&str, &str)]| Variant {
            name: engine.into(),
            engine: engine.into(),
            set: set.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect(),
            ..Variant::default()
        };
        let mut p = bench::make(Plan { variants: vec![side("v1.0.0", &[]), side("v1.0.1", &[])], ..Plan::default() }, 1).unwrap();
        assert!(bench::pin(&s.0, &cfg, &mut p).unwrap());
        let sha = |tag: &str| crate::update::sha256_file(&s.0.versions().join(tag).join(ENGINE_EXE)).unwrap();
        assert_eq!((p.variants[0].tag.as_str(), p.variants[0].exe_sha256.clone()), ("v1.0.0", sha("v1.0.0")));
        assert_eq!((p.variants[1].tag.as_str(), p.variants[1].exe_sha256.clone()), ("v1.0.1-local-283ec7ed", sha("v1.0.1-local-283ec7ed")));
        // Fixed once: a newer build installed later does not move it.
        add_version(&s, "v1.0.1-local-99999999", "third", 300);
        assert!(!bench::pin(&s.0, &cfg, &mut p).unwrap());
        assert_eq!(p.variants[1].tag, "v1.0.1-local-283ec7ed");
        // A side naming no engine is the player's chosen build.
        let mut chosen = bench::make(Plan { variants: vec![side("", &[]), side("", &[("SUSPECT_X", "1")])], ..Plan::default() }, 1).unwrap();
        bench::pin(&s.0, &cfg, &mut chosen).unwrap();
        assert_eq!(chosen.variants[0].tag, "v1.0.1-local-ffff0000");
        // The chosen build against its own tag, with the same switches: the same file twice.
        let mut same =
            bench::make(Plan { variants: vec![side("", &[]), side("v1.0.1-local-ffff0000", &[])], ..Plan::default() }, 1).unwrap();
        assert_eq!(bench::pin(&s.0, &cfg, &mut same).unwrap_err(), "bench_same");
        let mut missing = bench::make(Plan { variants: vec![side("v0.9", &[]), side("", &[])], ..Plan::default() }, 1).unwrap();
        assert_eq!(bench::pin(&s.0, &cfg, &mut missing).unwrap_err(), "bench_engine_missing");
        // A run's extra carries the side's SHA-256, and a session of another file is left out.
        assert_eq!(bench::extra(&s.0, &p, 1).exe_sha256, p.variants[p.runs[1].side].exe_sha256);
        let session = crate::sessions::Session {
            engine: "v1.0.1-local-ffff0000".into(),
            exe_sha256: sha("v1.0.1-local-ffff0000"),
            outcome: "ok".into(),
            ..crate::sessions::Session::default()
        };
        bench::finish(&s.0, &mut p, 1, &session);
        assert_eq!(p.runs[1].excluded, "engine");
        assert_eq!((p.runs[1].engine.as_str(), p.runs[1].exe_sha256.clone()), ("v1.0.1-local-ffff0000", sha("v1.0.1-local-ffff0000")));
    }

    #[test]
    fn should_find_the_engine_files_by_their_folders() {
        let s = Scratch::new("missing");
        let dir = s.0.root.clone();
        std::fs::create_dir_all(dir.join("D3D12")).unwrap();
        std::fs::create_dir_all(dir.join("shader-replace")).unwrap();
        std::fs::write(dir.join("SDL3.dll"), "x").unwrap();
        std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), "x").unwrap();
        assert!(missing(&dir).iter().all(|n| !NEEDED.contains(&n.as_str())), "{:?}", missing(&dir));
        if cfg!(not(windows)) {
            assert!(missing(&dir).is_empty(), "Proton brings its own Visual C++ runtime");
        }
        std::fs::remove_file(dir.join("D3D12").join("D3D12Core.dll")).unwrap();
        assert!(missing(&dir).contains(&r"D3D12\D3D12Core.dll".to_string()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_give_the_engine_wine_paths_and_keep_host_paths_for_the_launcher() {
        let (s, cfg) = ready("plan-wine");
        let start = plan(&s.0, &cfg, &pc(Arch::Ada), &Extra::default()).unwrap();
        for k in ["SUSPECT_CACHE_DIR", "SUSPECT_DATA_DIR", "SUSPECT_GAME_DIR", "SUSPECT_FSR_PATH", "SUSPECT_STREAMLINE_DIR", "SUSPECT_DLSS_PATH", "SUSPECT_MNK_BINDINGS", "SUSPECT_MODS_DIR"] {
            assert!(start.env[k].starts_with(r"Z:\") && !start.env[k].contains('/'), "{k}={}", start.env[k]);
        }
        assert_eq!(start.env["SUSPECT_GAME_DIR"], format!("Z:{}", cfg.game_dir.replace('/', r"\")));
        assert_eq!(start.args[1], format!(r"{}\{GAME_EXE}", start.env["SUSPECT_GAME_DIR"]));
        assert!(start.cache.starts_with(&s.0.root) && start.exe.starts_with(&s.0.root), "the launcher keeps host paths");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_start_the_engine_through_umu_run() {
        let (s, cfg) = ready("umu");
        let start = plan(&s.0, &cfg, &pc(Arch::Blackwell), &Extra::default()).unwrap();
        let c = engine_command_in(&start, &["prepare".to_string()], None);
        assert_eq!(c.get_program(), "umu-run");
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, [home::engine_path(&start.exe), "prepare".to_string()]);
        assert!(!start.env.contains_key("SUSPECT_LOG_FILE"), "per run: the pipeline identity must not change with it");
        assert_eq!(stderr_log(Path::new("/l/x-runtime.log")), PathBuf::from("/l/x-runtime.log.proton.log"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_start_umu_run_in_a_systemd_scope_when_there_is_one() {
        let (s, cfg) = ready("umu-scope");
        let start = plan(&s.0, &cfg, &pc(Arch::Blackwell), &Extra::default()).unwrap();
        let unit = "app-victory\\x2dsuspect-1_2".to_string();
        let c = engine_command_in(&start, &["prepare".to_string()], Some(unit.clone()));
        assert_eq!(c.get_program(), "systemd-run");
        let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let mut want = crate::platform::scope_args(&unit);
        want.extend(["umu-run".to_string(), home::engine_path(&start.exe), "prepare".to_string()]);
        assert_eq!(args, want);
    }

    #[cfg(windows)]
    #[test]
    fn should_keep_the_engine_log_as_stderr_on_windows() {
        assert_eq!(stderr_log(Path::new(r"C:\l\x-runtime.log")), PathBuf::from(r"C:\l\x-runtime.log"));
    }

    #[test]
    fn should_know_the_launchers_own_log_names_and_no_other() {
        for end in ["runtime.log", "prepare.log"] {
            let log = log_name(end);
            assert_eq!(log_of(&log), Some(log.as_str()));
            for beside in [".stdout.log", ".proton.log", ".launch.json", ".exit.json", ".frames.txt"] {
                assert_eq!(log_of(&format!("{log}{beside}")), Some(log.as_str()), "{log}{beside}");
            }
        }
        let log = "20261219-234747-123-0a1b2c3d-runtime.log";
        assert_eq!(log_of(log), Some(log));
        for other in [
            "gpu-hang-dred-next.txt",
            "crash.dmp",
            "20261213-170000-runtime.log",
            "x-runtime.log",
            "20261219-234747-123-0A1B2C3D-runtime.log",
            "20261219-234747-123-0a1b2c3-runtime.log",
            "20261219-234747-123-0a1b2c3d-other.log",
            "20261219-234747-123-0a1b2c3d-runtime.log.bak",
            "20261219-234747-123-0a1b2c3d-runtime.log.launch.4242-0.part",
            "20261219-234747-123-0a1b2c3d-runtime.log.proton.log.4242.part",
            "20261219-234747-123-0a1b2c3d-runtime.log.proton.log.frames.txt",
            "20261219-234747-123-0a1b2c3d-runtime.logx",
            "20261219-23474é-123-0a1b2c3d-runtime.log",
            "",
        ] {
            assert_eq!(log_of(other), None, "{other}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn should_name_windows_paths_as_before() {
        let (s, mut cfg) = ready("plan-windows");
        let game = cfg.game_dir.clone();
        cfg.game_dir.push('\\');
        let start = plan(&s.0, &cfg, &pc(Arch::Ada), &Extra::default()).unwrap();
        assert_eq!(start.env["SUSPECT_GAME_DIR"], game);
        assert_eq!(start.env["SUSPECT_CACHE_DIR"], s.0.cache().display().to_string());
        assert_eq!(start.args[1], Path::new(&cfg.game_dir).join(GAME_EXE).display().to_string());
    }

    #[test]
    fn should_know_the_engine_by_its_program_name_only() {
        use crate::platform::{prepare_pids, program_name};
        let w = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(program_name(r"Z:\home\a\versions\v2.7.0\victory-amd.exe"), "victory-amd.exe");
        assert_eq!(program_name("/usr/bin/python3"), "python3");
        assert_eq!(program_name(r"Z:\v\VICTORY-SUSPECT.EXE"), ENGINE_EXE);
        let procs = vec![
            (10, w(&["/usr/bin/python3", "/usr/bin/umu-run", r"Z:\v\victory-suspect.exe", "prepare"])),
            (11, w(&["start.exe", "/exec", r"Z:\v\victory-suspect.exe", "prepare"])),
            (12, w(&[r"Z:\v\victory-suspect.exe", "prepare"])),
            (13, w(&[r"Z:\v\VICTORY-SUSPECT.EXE", "run", r"Z:\g\game_scarlett_master.exe"])),
            (14, w(&[r"Z:\b\victory-amd.exe", "prepare"])),
        ];
        assert_eq!(prepare_pids(&procs, ENGINE_EXE), [12]);
        assert_eq!(running_of(&w(&["python3", "start.exe"])), "");
        assert_eq!(running_of(&w(&["victory-amd.exe"])), "other");
        assert_eq!(running_of(&w(&["victory-amd.exe", ENGINE_EXE])), "suspect");
    }

    #[test]
    fn should_need_an_engine_and_a_game() {
        let s = Scratch::new("plan-empty");
        assert_eq!(plan(&s.0, &Config::default(), &pc(Arch::Ampere), &Extra::default()).unwrap_err(), "no_engine");
        let (s, mut cfg) = ready("plan-nogame");
        cfg.game_dir.clear();
        assert_eq!(plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap_err(), "no_game");
    }

    #[test]
    fn should_start_the_nvidia_card_with_only_what_was_chosen() {
        let (s, mut cfg) = ready("plan");
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        assert_eq!(start.env["SUSPECT_NV_VRAM_GUARD"], "auto", "the automatic memory profile: the engine's rule by the budget");
        assert!(!start.env.contains_key("VICTORY_F10_START") && !start.env.contains_key("SUSPECT_ADAPTER"));
        assert!(start.env["SUSPECT_CACHE_DIR"].ends_with("suspect-cache"));
        // Named before NVIDIA's files are there: a first start once ran without DLSS for this.
        assert!(!start.root.join("dlss").exists() && start.env["SUSPECT_DLSS_PATH"].ends_with("dlss"));
        assert_eq!(start.args[2..], ["--execute", "--console", "series-s", "--", "-skipToIIS"].map(String::from));
        cfg.options.insert("upscaler".into(), "dlss".into());
        cfg.options.insert("frame_generation".into(), "2x".into());
        cfg.experiments.insert("SUSPECT_NV_FEED_QUEUES".into(), "1".into());
        cfg.experiments.insert("SUSPECT_NV_CORE_THREADS".into(), "nonsense".into());
        cfg.picture = "native-1440p".into();
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        assert_eq!(start.env["VICTORY_F10_START"], "upscaler=dlss;frame_generation=2x;frame_generator=dlss", "an RTX 30 generates with FSR in its place");
        assert_eq!((start.env["SUSPECT_RESOLUTION"].as_str(), start.console), ("2560x1440", "series-x"));
        assert!(start.env.contains_key("SUSPECT_NV_FEED_QUEUES") && !start.env.contains_key("SUSPECT_NV_CORE_THREADS"));
    }

    #[test]
    fn should_hold_generation_off_when_measuring_and_be_gentle_after_a_crash() {
        let (s, mut cfg) = ready("plan-extra");
        cfg.options.insert("frame_generation".into(), "2x".into());
        cfg.options.insert("motion_blur".into(), "off".into());
        cfg.experiments.insert("SUSPECT_NV_FEED_QUEUES".into(), "1".into());
        let measured = plan(&s.0, &cfg, &pc(Arch::Ada), &Extra { real_frames: true, ..Extra::default() }).unwrap();
        let rows = &measured.env["VICTORY_F10_START"];
        assert!(rows.contains("motion_blur=off") && rows.ends_with(";!frame_generation=off"), "the last one counts: {rows}");
        let safe = plan(&s.0, &cfg, &pc(Arch::Ada), &Extra { safe: true, ..Extra::default() }).unwrap();
        assert_eq!(safe.env["SUSPECT_ASYNC_COMPUTE"], "0");
        assert!(!safe.env.contains_key("SUSPECT_NV_FEED_QUEUES") && safe.env["VICTORY_F10_START"].contains("!ray_tracing=off"));
        assert!(measured.env.contains_key("SUSPECT_MODS_DIR") && !measured.settings.contains_key("mods"), "the same variables with and without mods");
        std::fs::create_dir_all(s.0.mods()).unwrap();
        std::fs::write(s.0.mods().join("own.asi"), "x").unwrap();
        let with = |safe| plan(&s.0, &cfg, &pc(Arch::Ada), &Extra { safe, ..Extra::default() }).unwrap();
        assert_eq!((with(false).env["SUSPECT_MODS_DIR"].clone(), with(false).settings["mods"].as_str()), (home::engine_path(&s.0.mods()), "1"));
        assert!(with(true).env["SUSPECT_NO_MODS"] == "1" && !with(true).env.contains_key("SUSPECT_MODS_DIR"), "a gentle start has no mods");
        for (k, v) in SAFE_ROWS {
            assert!(crate::options::known(k, v), "{k}={v}");
        }
    }

    #[test]
    fn should_take_the_output_size_the_player_picked_first() {
        let ini = "; x\nresolution = 1920x1080 ; note\nresolution_picked = series-x\n";
        assert_eq!(output_size(Some("1280x720"), "series-x", ini), Some(("1280x720".into(), true)));
        assert_eq!(output_size(None, "series-x", ini), Some(("1920x1080".into(), true)));
        assert_eq!(output_size(None, "1080p-upscaled", "resolution = 1920x1080\nresolution_picked = 1080p-fsr\n"), Some(("1920x1080".into(), true)));
        assert_eq!(output_size(None, "native-1440p", ini), Some(("2560x1440".into(), false)));
        assert_eq!(output_size(None, "", "resolution = default\n"), None);
    }

    #[test]
    fn should_prepare_again_only_for_what_changes_the_pipelines() {
        let (s, mut cfg) = ready("prepare-key");
        let key = |cfg: &Config| prepare_key(&plan(&s.0, cfg, &pc(Arch::Ampere), &Extra::default()).unwrap());
        let base = key(&cfg);
        cfg.options.insert("motion_blur".into(), "off".into());
        cfg.experiments.insert("SUSPECT_NV_FEED_QUEUES".into(), "1".into());
        assert_eq!(key(&cfg), base);
        cfg.options.insert("vignette".into(), "off".into());
        assert_ne!(key(&cfg), base);
    }

    /// The ultrawide choice, DLSS 5, Ray Reconstruction and the add-ons found prepare nothing again.
    #[test]
    fn should_not_prepare_again_for_ultrawide_dlss_5_or_add_ons() {
        let (s, mut cfg) = ready("prepare-key-new");
        let key = |cfg: &Config| prepare_key(&plan(&s.0, cfg, &pc(Arch::Blackwell), &Extra::default()).unwrap());
        let base = key(&cfg);
        for (k, v) in [("ultrawide", "on"), ("neural_rendering", "on"), ("neural_rendering_scale", "50%"), ("ray_reconstruction", "on")] {
            cfg.options.insert(k.into(), v.into());
        }
        let game = Path::new(&cfg.game_dir).to_path_buf();
        std::fs::create_dir_all(game.join("DLC")).unwrap();
        std::fs::write(game.join("DLC").join("MicrosoftGame.config"), "<Game><StoreId>9PN4LLBR8RCH</StoreId></Game>").unwrap();
        let start = plan(&s.0, &cfg, &pc(Arch::Blackwell), &Extra::default()).unwrap();
        assert_eq!(start.env["SUSPECT_OWNED"], "9PN4LLBR8RCH");
        assert_eq!(start.env["VICTORY_F10_START"], "ultrawide=on;ray_reconstruction=on;neural_rendering=on;neural_rendering_scale=50%");
        assert_eq!(key(&cfg), base);
    }

    /// F9's monitor moved to the top centre (or any corner) goes to the engine as its row and
    /// prepares nothing again.
    #[test]
    fn should_not_prepare_again_for_the_monitor_position() {
        let (s, mut cfg) = ready("prepare-key-monitor");
        let key = |cfg: &Config| prepare_key(&plan(&s.0, cfg, &pc(Arch::Ampere), &Extra::default()).unwrap());
        let base = key(&cfg);
        for v in ["top centre", "bottom right"] {
            cfg.options.insert("monitor_corner".into(), v.into());
            let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
            assert_eq!(start.env["VICTORY_F10_START"], format!("monitor_corner={v}"));
            assert!(!start.env.contains_key("SUSPECT_MONITOR_CORNER"), "the game menu's row stays the player's");
            assert_eq!(key(&cfg), base, "{v}");
        }
    }

    /// The player's MFG Unlocker goes to the engine only while it is a `.dll` file that is there,
    /// and prepares nothing again.
    #[test]
    fn should_hand_the_mfg_unlocker_over_only_while_the_file_is_there() {
        let (s, mut cfg) = ready("plan-unlocker");
        let start = |cfg: &Config, extra: &Extra| plan(&s.0, cfg, &pc(Arch::Ampere), extra).unwrap();
        let base = prepare_key(&start(&cfg, &Extra::default()));
        let dll = s.0.root.join("tools").join("MFGUnlocker.dll");
        cfg.mfg_unlocker = dll.display().to_string();
        assert!(!start(&cfg, &Extra::default()).env.contains_key(crate::unlocker::ENV), "not there yet");
        std::fs::create_dir_all(dll.parent().unwrap()).unwrap();
        std::fs::write(&dll, "x").unwrap();
        let on = start(&cfg, &Extra::default());
        assert_eq!(on.env[crate::unlocker::ENV], home::engine_path(&dll), "the path as the engine names it");
        assert_eq!(on.settings["mfg_unlocker"], "on", "the session says it was on, not where it is");
        assert_eq!(prepare_key(&on), base, "no preparation again");
        assert!(!start(&cfg, &Extra { safe: true, ..Extra::default() }).env.contains_key(crate::unlocker::ENV), "not in a gentle run");
        cfg.mfg_unlocker = s.0.root.join("tools").join("notes.txt").display().to_string();
        std::fs::write(&cfg.mfg_unlocker, "x").unwrap();
        assert!(!start(&cfg, &Extra::default()).env.contains_key(crate::unlocker::ENV), "only a .dll");
        cfg.mfg_unlocker = "MFGUnlocker.dll".into();
        assert!(!start(&cfg, &Extra::default()).env.contains_key(crate::unlocker::ENV), "only a full path");
    }

    /// Where NVIDIA's generation is not there the engine generates with AMD's runtime, from the
    /// folder `SUSPECT_FSR_PATH` names.
    #[test]
    fn should_see_the_fsr_runtime_where_the_engine_loads_it() {
        let (s, cfg) = ready("plan-fsr");
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        assert!(!fsr_runtime(&start.root));
        let fsr = start.root.join("fsr");
        assert_eq!(start.env["SUSPECT_FSR_PATH"], home::engine_path(&fsr));
        std::fs::create_dir_all(&fsr).unwrap();
        std::fs::write(fsr.join("amd_fidelityfx_loader_dx12.dll"), "x").unwrap();
        assert!(fsr_runtime(&start.root));
    }

    #[test]
    fn should_hand_the_ultrawide_choice_made_here_over_the_game_files() {
        let (s, mut cfg) = ready("plan-ultrawide");
        let wide = |cfg: &Config| plan(&s.0, cfg, &pc(Arch::Ampere), &Extra::default()).unwrap().env["VICTORY_ULTRAWIDE"].clone();
        assert_eq!(wide(&cfg), "auto", "no file, nothing chosen");
        let ini = ini_path(&s.0);
        std::fs::create_dir_all(ini.parent().unwrap()).unwrap();
        std::fs::write(&ini, "ultrawide = off\n").unwrap();
        assert_eq!(wide(&cfg), "off", "the game menu's");
        cfg.options.insert("ultrawide".into(), "on".into());
        assert_eq!(wide(&cfg), "on", "the launcher's");
        cfg.options.insert("ultrawide".into(), "auto".into());
        assert_eq!(wide(&cfg), "auto");
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        assert!(!start.env.contains_key("SUSPECT_ULTRAWIDE"), "the game menu's row stays the player's");
        assert_eq!(start.env["VICTORY_F10_START"], "ultrawide=auto");
        assert!(!start.env.contains_key("SUSPECT_OWNED"), "no add-on package in the game folder");
    }

    #[test]
    fn should_prepare_again_when_proton_changes_the_shader_interface() {
        let (s, cfg) = ready("prepare-key-proton");
        let mut start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        let base = prepare_key(&start);
        start.env.insert("WINEPREFIX".into(), "/home/a/proton".into());
        assert_eq!(prepare_key(&start), base);
        start.env.insert("PROTON_VKD3D_DESCRIPTOR_HEAP".into(), "1".into());
        let heap = prepare_key(&start);
        assert_ne!(heap, base);
        start.env.insert("VKD3D_DEBUG".into(), "err".into());
        assert_eq!(prepare_key(&start), heap, "the log level makes no other pipelines");
        start.env.insert("VKD3D_CONFIG".into(), "fault".into());
        assert_ne!(prepare_key(&start), heap);
    }

    #[test]
    fn should_prepare_again_for_another_proton_build() {
        let (s, cfg) = ready("prepare-key-build");
        let mut start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        let base = prepare_key(&start);
        start.runtime = "1797275376 GE-Proton11-19".into();
        let one = prepare_key(&start);
        start.runtime = "1797999999 GE-Proton11-20".into();
        assert!(one != base && prepare_key(&start) != one);
    }

    #[test]
    fn should_prepare_again_once_the_pipeline_folder_it_used_is_removed() {
        let (s, cfg) = ready("host-folder");
        let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        let log = s.0.root.join("x-prepare.log");
        std::fs::write(&log, "INFO bogdy_gpu::pipeline::blobs: pipeline blobs: this host's entries (...) folder=blobs-5a1c03e7d2b94f68 build=1\n").unwrap();
        std::fs::create_dir_all(start.cache.join("pipelines/blobs-5a1c03e7d2b94f68")).unwrap();
        home::write_atomic(&start.cache.join(MARKS), serde_json::json!({ prepare_key(&start): 1 }).to_string().as_bytes()).unwrap();
        note_host(&start, &log);
        assert!(prepared(&start));
        assert!(crate::pipelines::remove_stale(&start.cache, home::now() + 13 * 86_400).is_empty());
        assert_eq!(crate::pipelines::remove_stale(&start.cache, home::now() + 15 * 86_400), ["blobs-5a1c03e7d2b94f68"]);
        assert!(!prepared(&start));
    }

    /// vkd3d-proton's pipeline cache is tied to the driver, so the engine's `blobs-<host>` folder is new after an update.
    #[test]
    fn should_prepare_again_for_another_driver() {
        let (s, cfg) = ready("prepare-key-driver");
        let mut start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
        let base = prepare_key(&start);
        start.driver = String::new();
        assert_eq!(prepare_key(&start), base, "no driver known: the key of Windows and of earlier launchers");
        start.driver = "580.95.05".into();
        let one = prepare_key(&start);
        start.driver = "590.44.01".into();
        assert!(one != base && prepare_key(&start) != one);
    }

    #[test]
    fn should_note_the_proton_build_with_the_run() {
        let start = Start { tag: "v1.0.1".into(), console: "series-x", ..Start::default() };
        let windows = launch_note(&start);
        assert_eq!(windows, serde_json::json!({ "Engine": "suspect", "Version": "v1.0.1", "Console": "series-x", "Picture": "", "Settings": {} }));
        let proton = launch_note(&Start { runtime: "1797275376 GE-Proton11-19".into(), ..start });
        assert_eq!(proton["Proton"], "1797275376 GE-Proton11-19");
        assert_eq!(proton.as_object().unwrap().len(), 6);
        let driver = launch_note(&Start { runtime: "1797275376 GE-Proton11-19".into(), driver: "580.95.05".into(), ..Start::default() });
        assert_eq!(driver["Driver"], "580.95.05");
    }

    #[test]
    fn should_read_the_one_byte_exit_code_proton_passes_on() {
        assert_eq!(outcome_of(0, false, true), "clean");
        assert_eq!(outcome_of(CLOSED & 0xFF, false, true), "closed");
        assert_eq!(outcome_of(5, true, true), "gpu");
        for code in [0x05, 0x09, 0x1D, 0x94, 0xFD, 101] {
            assert_eq!(outcome_of(code, false, true), "crash", "{code:#x}");
        }
        assert_eq!(outcome_of(1, false, true), "error");
        assert_eq!(outcome_of(5, false, false), "error", "Windows has the whole code");
        assert_eq!(outcome_of(0x3A, false, false), "error");
    }

    #[test]
    fn should_read_the_preparation_progress() {
        assert_eq!(progress_of("containers   scanning for shaders (files scanned: 12, found 3)"), Some(("scanning", 12, 0)));
        assert_eq!(progress_of("PROGRESS 10/400"), Some(("translating", 10, 400)));
        assert_eq!(progress_of("prepare      7 / 90 made"), Some(("making", 7, 90)));
        assert_eq!(progress_of("prepare 9 / 3 made"), None);
        assert_eq!(progress_of("something else"), None);
    }

    #[test]
    fn should_order_versions_and_refuse_odd_tags() {
        let mut v = ["1.0.0", "1.0.0-alpha.2", "1.0.0-alpha.10", "1.0.1-beta.1", "1.0.0-beta.1"];
        v.sort_by_key(|v| version_key(v));
        assert_eq!(v, ["1.0.0-alpha.2", "1.0.0-alpha.10", "1.0.0-beta.1", "1.0.0", "1.0.1-beta.1"]);
        for bad in ["", "1.0", "v1/..", "v1..2", "v1 0", r"v1\x"] {
            assert!(!tag_ok(bad), "{bad}");
        }
        assert!(tag_ok("v1.0.0-alpha.1"));
    }

    #[test]
    fn should_tell_how_a_run_ended() {
        assert_eq!(outcome(0, false), "clean");
        assert_eq!(outcome(CLOSED, false), "closed");
        assert_eq!(outcome(1, true), "gpu");
        assert_eq!(outcome(0xC000_0005, false), "crash");
        assert_eq!(outcome(1, false), "error");
    }

    /// The four profiles: none, the shader pack, the six 8 GB levers, and all seven; each made of
    /// experiments with a value they offer, none on by default.
    #[test]
    fn profiles_are_experiments_off_by_default() {
        let of = |name: &str| -> BTreeMap<&str, &str> { PROFILES.iter().find(|p| p.0 == name).unwrap().1.iter().copied().collect() };
        for (name, set) in PROFILES {
            for (k, v) in *set {
                assert!(experiment_ok(k, v), "{name}: {k}={v}");
            }
        }
        assert_eq!(PROFILES.iter().map(|p| p.0).collect::<Vec<_>>(), ["current", "shader_pack", "vram8", "max"]);
        assert!(of("current").is_empty());
        assert_eq!(of("shader_pack").len(), 1);
        assert_eq!(of("vram8").len(), 6);
        let mut both = of("shader_pack");
        both.extend(of("vram8"));
        assert_eq!(of("max"), both);
        assert!(Config::default().experiments.is_empty());
    }

    /// Each profile chosen puts exactly its switches in the engine's start, keeps one preparation per set
    /// of translator switches (the 8 GB levers share the plain one), and none reaches an engine 1.0.0.
    #[test]
    fn each_profile_reaches_the_engine_with_its_own_preparation() {
        let (s, mut cfg) = ready("plan-profiles");
        let newer = s.0.versions().join("v1.0.1-local-283ec7ed");
        std::fs::create_dir_all(&newer).unwrap();
        std::fs::write(newer.join(ENGINE_EXE), "y").unwrap();
        note_installed(&newer, &Installed { tag: "v1.0.1-local-283ec7ed".into(), version: "1.0.1".into(), ..Installed::default() }).unwrap();
        let every: std::collections::BTreeSet<&str> = PROFILES.iter().flat_map(|p| p.1.iter().map(|kv| kv.0)).collect();
        let mut keys = BTreeMap::new();
        for (name, set) in PROFILES {
            cfg.experiments.retain(|k, _| !every.contains(k.as_str()));
            cfg.experiments.extend(set.iter().map(|&(k, v)| (k.to_string(), v.to_string())));
            for (tag, gets) in [("v1.0.1-local-283ec7ed", true), ("v1.0.0-alpha.1", false)] {
                cfg.selected = tag.into();
                let start = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra::default()).unwrap();
                assert_eq!(start.tag, tag);
                let given: BTreeMap<&str, &str> =
                    start.env.iter().filter(|(k, _)| every.contains(k.as_str())).map(|(k, v)| (k.as_str(), v.as_str())).collect();
                let wanted: BTreeMap<&str, &str> = if gets { set.iter().copied().collect() } else { BTreeMap::new() };
                assert_eq!(given, wanted, "{name} on {tag}");
                // What the session is noted with says the same.
                assert!(set.iter().all(|(k, _)| start.settings.contains_key(*k) == gets), "{name} on {tag}");
                if gets {
                    keys.insert(*name, prepare_key(&start));
                }
            }
        }
        assert_eq!(keys["current"], keys["vram8"], "the levers change no pipeline: the same preparation");
        assert_eq!(keys["shader_pack"], keys["max"]);
        assert_ne!(keys["current"], keys["shader_pack"], "the pack's shaders are prepared apart, the plain ones kept");
        // A benchmark side is given its profile the same way, and an older engine is left without it.
        let side = |profile: &str| -> BTreeMap<String, String> {
            let on: BTreeMap<&str, &str> = PROFILES.iter().find(|p| p.0 == profile).unwrap().1.iter().copied().collect();
            every.iter().map(|k| (k.to_string(), on.get(k).copied().unwrap_or("").to_string())).collect()
        };
        cfg.selected = "v1.0.1-local-283ec7ed".into();
        let bench = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra { set: side("max"), ..Extra::default() }).unwrap();
        assert!(every.iter().all(|k| bench.env.get(*k).map(String::as_str) == Some("1")));
        // The player plays with the whole profile; a benchmark's plain side still runs without any of it,
        // with the same variables (and so the same preparation) as a start with no profile.
        cfg.experiments.extend(side("max").into_iter().filter(|(_, v)| !v.is_empty()));
        let plain = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra { set: side("current"), ..Extra::default() }).unwrap();
        assert!(!plain.env.keys().chain(plain.settings.keys()).any(|k| every.contains(k.as_str())));
        assert_eq!(prepare_key(&plain), keys["current"]);
        let pack = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra { set: side("shader_pack"), ..Extra::default() }).unwrap();
        assert_eq!(pack.env.keys().filter(|k| every.contains(k.as_str())).collect::<Vec<_>>(), ["SUSPECT_SHADER_PACK_101"]);
        assert_eq!(prepare_key(&pack), keys["shader_pack"]);
        cfg.selected = "v1.0.0-alpha.1".into();
        let old = plan(&s.0, &cfg, &pc(Arch::Ampere), &Extra { set: side("max"), ..Extra::default() }).unwrap();
        assert!(!old.env.keys().any(|k| every.contains(k.as_str())));
    }

    /// An engine older than an experiment is not given it (it would prepare every pipeline again);
    /// anything that is not an experiment is given to every engine.
    #[test]
    fn an_older_engine_is_not_given_a_newer_experiment() {
        assert!(!given_to("SUSPECT_SHADER_PACK_101", "1.0.0"));
        assert!(!given_to("SUSPECT_COMPACT_TIGHT", "1.0.0-beta.2"));
        assert!(given_to("SUSPECT_SHADER_PACK_101", "1.0.1"));
        assert!(given_to("SUSPECT_SHADER_PACK_101", "1.2.0"));
        assert!(given_to("SUSPECT_NV_FEED_QUEUES", "1.0.0"));
        assert!(given_to("SUSPECT_SOMETHING_ELSE", "1.0.0"));
    }

    /// The launcher is shown as v1.1; tools order it as 1.1.0, newer than every 1.0.x and the 1.1.0-beta.
    #[test]
    fn the_shown_version_is_the_packages() {
        let shown = crate::LABEL.strip_prefix('v').unwrap();
        assert!(shown == crate::VERSION || format!("{shown}.0") == crate::VERSION);
        assert!(version_key("1.1.0") > version_key("1.0.1"));
        assert!(version_key("1.1.0") > version_key("1.1.0-beta"));
        assert!(version_key("1.1.0") < version_key("1.1.1"));
    }

    /// Engines before 1.1 get the same switches under their former names; 1.1 and later the new ones.
    #[test]
    fn older_engines_get_the_former_switch_names() {
        assert!(!names_switches_suspect("1.0.1"));
        assert!(!names_switches_suspect("1.0.1-local-283ec7ed"));
        assert!(names_switches_suspect("1.1.0-beta"));
        assert!(names_switches_suspect("1.1.0"));
        assert!(names_switches_suspect("1.2.0-beta.1"));
        assert_eq!(former_name("SUSPECT_DSTORAGE_WORKERS"), concat!("BOG", "DY_DSTORAGE_WORKERS"));
        assert_eq!(former_name("VICTORY_SUSPECT_HOME"), "VICTORY_SUSPECT_HOME");
        assert_eq!(current_name(concat!("BOG", "DY_NV_HOLD_FREED_VIEWS")), "SUSPECT_NV_HOLD_FREED_VIEWS");
        assert_eq!(current_name("VODKA_BATCH_DETILE"), "SUSPECT_BATCH_DETILE");
        assert_eq!(current_name("SUSPECT_SDL"), "SUSPECT_SDL");
        let old = Start { former_names: true, ..Start::default() };
        assert_eq!(old.name_for_engine("SUSPECT_GAME_DIR"), concat!("BOG", "DY_GAME_DIR"));
        assert_eq!(old.name_for_engine("VICTORY_F10_START"), "VICTORY_F10_START");
        assert_eq!(Start::default().name_for_engine("SUSPECT_GAME_DIR"), "SUSPECT_GAME_DIR");
    }

    /// The preparation key of an engine before 1.1 is the one it had with a launcher before 1.1
    /// (the same names hashed): updating the launcher does not prepare that engine again.
    #[test]
    fn an_older_engine_keeps_its_preparation_key() {
        let env = |p: &str| [("GAME_DIR", "G:\\game"), ("COMPACT_TIGHT", "1"), ("SHADER_PACK_101", "1")]
            .iter()
            .map(|(k, v)| (format!("{p}{k}"), v.to_string()))
            .collect::<BTreeMap<_, _>>();
        let before = Start { exe_sha256: "e".repeat(64), console: "series-x", env: env(concat!("BOG", "DY_")), ..Start::default() };
        let now = Start { former_names: true, env: env("SUSPECT_"), ..before.clone() };
        // A launcher before 1.1 hashed its own names with its own list, which named them the old way.
        let mut h = sha2::Sha256::new();
        use sha2::Digest;
        h.update(before.exe_sha256.as_bytes());
        h.update(before.console.as_bytes());
        for (k, v) in &before.env {
            if k.ends_with("GAME_DIR") || k.ends_with("SHADER_PACK_101") {
                h.update(format!("\n{k}={v}").as_bytes());
            }
        }
        assert_eq!(prepare_key(&now), hex::encode(h.finalize())[..32].to_string());
    }

    /// A translator switch makes a start another preparation; none set, the key is what it was.
    #[test]
    fn translation_switches_are_part_of_the_preparation() {
        let start = |env: &[(&str, &str)]| Start {
            exe: PathBuf::new(),
            exe_sha256: "e".repeat(64),
            console: "series-x",
            env: env.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect(),
            ..Start::default()
        };
        let plain = prepare_key(&start(&[("SUSPECT_GAME_DIR", "G:\\game")]));
        assert_eq!(plain, prepare_key(&start(&[("SUSPECT_GAME_DIR", "G:\\game"), ("SUSPECT_COMPACT_TIGHT", "1")])));
        let pack = prepare_key(&start(&[("SUSPECT_GAME_DIR", "G:\\game"), ("SUSPECT_SHADER_PACK_101", "1")]));
        assert_ne!(plain, pack);
        assert_ne!(pack, prepare_key(&start(&[("SUSPECT_GAME_DIR", "G:\\game"), ("SUSPECT_LDS_JOIN", "1")])));
    }

    /// Every switch offered is one the engine reads.
    #[test]
    fn should_offer_only_switches_the_engine_has() {
        let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/scripts/engine-switches.txt");
        let Ok(list) = std::fs::read_to_string(list) else { return };
        for k in EXPERIMENTS.iter().map(|e| e.key).chain(["SUSPECT_NV_VRAM_GUARD", "SUSPECT_FRAME_TIMES", "SUSPECT_VRAM_TARGET_PCT", "SUSPECT_KEPT_MIPS_MB", "SUSPECT_INFLATE_CACHE_MB", "SUSPECT_ADAPTER", crate::unlocker::ENV]) {
            assert!(list.lines().any(|l| l.trim() == k), "{k}");
        }
    }

    /// The translator switches the preparation follows are the engine's own list, word for word.
    #[test]
    fn translation_switches_are_the_engines() {
        let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates/bogdy-shader/src/lib.rs");
        let Ok(lib) = std::fs::read_to_string(lib) else { return };
        let list = lib.split("pub const SWITCHES: &[&str] = &[").nth(1).and_then(|r| r.split("];").next()).expect("SWITCHES");
        let theirs: Vec<&str> = list.split(',').map(|w| w.trim().trim_matches('"')).filter(|w| !w.is_empty()).collect();
        assert_eq!(theirs, TRANSLATION_SWITCHES);
    }
}
