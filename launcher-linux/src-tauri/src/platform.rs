// SPDX-License-Identifier: GPL-3.0-or-later
//! Linux text and path logic, compiled on every system so its tests run on Windows too.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use crate::gpu::{self, Arch, Card};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn absolute(env: Lookup, key: &str) -> Option<PathBuf> {
    env(key).filter(|v| v.starts_with('/')).map(PathBuf::from)
}

pub fn home(env: Lookup) -> Option<PathBuf> {
    absolute(env, "HOME")
}

fn xdg(env: Lookup, key: &str, under_home: &str) -> Option<PathBuf> {
    absolute(env, key).or_else(|| home(env).map(|h| h.join(under_home)))
}

pub fn data_home(env: Lookup) -> Option<PathBuf> {
    xdg(env, "XDG_DATA_HOME", ".local/share")
}

pub fn cache_home(env: Lookup) -> Option<PathBuf> {
    xdg(env, "XDG_CACHE_HOME", ".cache")
}

pub fn config_home(env: Lookup) -> Option<PathBuf> {
    xdg(env, "XDG_CONFIG_HOME", ".config")
}

/// `XDG_DOCUMENTS_DIR` from the text of `user-dirs.dirs`, else `$HOME/Documents`.
pub fn documents(env: Lookup, user_dirs: Option<&str>) -> Option<PathBuf> {
    let home = home(env);
    let named = user_dirs
        .and_then(|text| text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR=")))
        .map(|v| v.trim().trim_matches('"'))
        .and_then(|v| match v.strip_prefix("$HOME") {
            Some(rest) => home.as_ref().map(|h| PathBuf::from(format!("{}{rest}", h.display()))),
            None => Some(PathBuf::from(v)),
        })
        .filter(|p| p.has_root() && Some(p) != home.as_ref());
    named.or_else(|| home.map(|h| h.join("Documents")))
}

pub fn lang_of(env: Lookup) -> &'static str {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| env(k).filter(|v| !v.is_empty())).unwrap_or_default();
    crate::ui_language(&locale).unwrap_or("en")
}

/// `date +%z` ("+0530", "-0800") as seconds east of UTC.
pub fn parse_utc_offset(text: &str) -> Option<i64> {
    let t = text.trim();
    let sign = match t.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &t[1..];
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (i64, i64) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    Some(sign * (h * 3600 + m * 60))
}

/// The free space in GiB from `df -Pk <path>` (POSIX output, KiB blocks).
pub fn parse_df_free_gb(text: &str) -> Option<u64> {
    let kib: u64 = text.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    Some(kib >> 20)
}

/// The name Wine gives a Linux path on its `Z:` drive.
pub fn wine_path(unix: &str) -> String {
    let parts: Vec<&str> = unix.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    format!(r"Z:\{}", parts.join(r"\"))
}

/// Wine's `Z:` names cannot hold `:` or `\`, and the engine reads each setting as one line.
pub fn wine_nameable(unix: &str) -> bool {
    unix.starts_with('/') && !unix.contains([':', '\\', '\n', '\r'])
}

/// `GE-Proton11-16` -> (11, 16). `-rc1`, `.1` or `-x86_64` may follow, nothing else.
pub fn ge_version(name: &str) -> Option<(u32, u32)> {
    let rest = name.strip_prefix("GE-Proton")?;
    let (major, tail) = rest.split_once('-')?;
    let minor: String = tail.chars().take_while(char::is_ascii_digit).collect();
    let after = &tail[minor.len()..];
    if !(after.is_empty() || after.starts_with('-') || after.starts_with('.')) {
        return None;
    }
    Some((major.parse().ok()?, minor.parse().ok()?))
}

pub const GE_MINIMUM: (u32, u32) = (11, 16);

/// `path` is a folder with an executable `proton` in it.
#[derive(Clone, Debug, PartialEq)]
pub struct ProtonPick {
    pub path: PathBuf,
    pub name: String,
    /// GE-Proton older than `GE_MINIMUM` and no Proton Experimental: it may not work.
    pub old: bool,
}

/// The GE-Proton a folder holds: its own name, else the name in its `version` file ("<time> <name>").
pub fn ge_name(folder: &str, version_file: Option<&str>) -> Option<String> {
    if ge_version(folder).is_some() {
        return Some(folder.to_string());
    }
    let text = version_file?.trim();
    let name = text.split_once(char::is_whitespace).map_or(text, |(_, n)| n.trim());
    ge_version(name).is_some().then(|| name.to_string())
}

/// The newest GE-Proton from `GE_MINIMUM` on, else Proton Experimental, else the newest GE-Proton (old).
/// `ge`: each folder with its GE name, the first of one version preferred.
pub fn choose_proton(ge: &[(PathBuf, String)], experimental: Option<&Path>) -> Option<ProtonPick> {
    // `max_by_key` keeps the last of equals.
    let best = ge.iter().rev().filter_map(|(p, name)| Some((ge_version(name)?, p, name))).max_by_key(|(v, ..)| *v);
    let pick = |p: &Path, name: String, old: bool| ProtonPick { path: p.to_path_buf(), name, old };
    match (best, experimental) {
        (Some((v, p, name)), _) if v >= GE_MINIMUM => Some(pick(p, name.clone(), false)),
        (_, Some(e)) => Some(pick(e, e.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), false)),
        (Some((_, p, name)), None) => Some(pick(p, name.clone(), true)),
        _ => None,
    }
}

/// Where Steam keeps its compatibility tools and Proton.
pub fn steam_roots(env: Lookup) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(h) = home(env) {
        out.push(h.join(".local/share/Steam"));
        out.push(h.join(".steam/root"));
        out.push(h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        out.push(h.join("snap/steam/common/.local/share/Steam"));
    }
    out.push(PathBuf::from("/usr/share/steam"));
    out
}

/// The libraries `steamapps/libraryfolders.vdf` lists (`"path" "/mnt/games/SteamLibrary"`).
pub fn library_paths(vdf: &str) -> Vec<PathBuf> {
    let unescape = |v: &str| {
        let mut out = String::new();
        let mut chars = v.chars();
        while let Some(c) = chars.next() {
            out.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
        }
        out
    };
    vdf.lines()
        .filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().strip_prefix('"')?.strip_suffix('"').map(unescape))
        .filter(|p| p.starts_with('/'))
        .map(PathBuf::from)
        .collect()
}

/// A line the engine printed to standard error, which its own log holds already: it starts with
/// an RFC 3339 time, dimmed unless `NO_COLOR` is set.
pub fn engine_line(line: &[u8]) -> bool {
    const SHAPE: &[u8; 19] = b"0000-00-00T00:00:00";
    let t = line.strip_prefix(b"\x1b[2m").unwrap_or(line);
    let Some(head) = t.get(..SHAPE.len()) else { return false };
    if !head.iter().zip(SHAPE).all(|(&b, &s)| if s == b'0' { b.is_ascii_digit() } else { b == s }) {
        return false;
    }
    let mut rest = &t[SHAPE.len()..];
    if let Some(fraction) = rest.strip_prefix(b".") {
        let digits = fraction.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        rest = &fraction[digits..];
    }
    matches!(rest.first(), Some(b'Z' | b'+' | b'-'))
}

/// Whether `line` is the engine's, given whether the line before it was: a line with its time, or one
/// indented two spaces right below one of the engine's, as its long reports go on (written in one piece).
pub fn engine_part(line: &[u8], after_engine: bool) -> bool {
    engine_line(line) || (after_engine && line.starts_with(b"  "))
}

/// Folders pressure-vessel's container shows without being asked.
const SEEN: [&str; 9] = ["/home/", "/usr/", "/run/", "/tmp/", "/nix/", "/etc/", "/dev/", "/sys/", "/proc/"];

/// `PRESSURE_VESSEL_FILESYSTEMS_RW`: `inherited`, then each folder the container would not show.
pub fn exposed(paths: &[&Path], inherited: Option<&str>) -> String {
    let inherited = inherited.unwrap_or("");
    let mut out: Vec<&str> = inherited.split(':').filter(|p| !p.is_empty()).collect();
    for p in paths.iter().filter_map(|p| p.to_str()) {
        let hidden = p.starts_with("/run/media/") || (p.starts_with('/') && p != "/" && !SEEN.iter().any(|s| p.starts_with(s)));
        if hidden && !p.contains(':') && !out.contains(&p) {
            out.push(p);
        }
    }
    out.join(":")
}

#[derive(Clone, Copy)]
pub struct WineStart<'a> {
    pub prefix: &'a Path,
    pub proton: &'a Path,
    /// The engine version's folder.
    pub install: &'a Path,
    /// The NVIDIA card's name on a PC with another graphics processor.
    pub card: Option<&'a str>,
    /// Every folder the engine reads or writes.
    pub folders: &'a [&'a Path],
}

const HEAP: &str = "PROTON_VKD3D_DESCRIPTOR_HEAP";

/// "1" when the player turns it on, the environment's value when they turn it off. Left to the launcher: the environment's value,
/// else "1" where this start has VK_EXT_descriptor_heap `turned_off`, because some PCs then lose the device (Xid 13, 31 or 109).
pub fn descriptor_heap(choice: Option<bool>, turned_off: bool, env: Lookup) -> Option<(String, String)> {
    let own = env(HEAP).filter(|v| !v.is_empty());
    let value = match choice {
        Some(true) => Some("1".into()),
        Some(false) => own,
        None => own.or_else(|| turned_off.then(|| "1".into())),
    };
    value.map(|v| (HEAP.into(), v))
}

/// Whether a vkd3d-proton library (`d3d12core.dll`) reads the variable: GE-Proton's does, since 11-19 turns the extension off on NVIDIA's driver.
pub fn reads_descriptor_heap(library: &[u8]) -> bool {
    library.windows(HEAP.len()).any(|w| w == HEAP.as_bytes())
}

/// Whether a run that lost the device is worth trying again with the descriptor heap on.
pub fn suggest_descriptor_heap(device_lost: bool, settings: &BTreeMap<String, String>) -> bool {
    device_lost && settings.get(HEAP).is_none_or(|v| v != "1")
}

const DMABUF: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

/// What the launcher sets before its window opens: WebKit's DMA-BUF renderer off, unless the player set `WEBKIT_DISABLE_DMABUF_RENDERER` to anything.
pub fn window_env(env: Lookup) -> Option<(&'static str, &'static str)> {
    env(DMABUF).is_none().then_some((DMABUF, "1"))
}

const VKD3D_CONFIG: &str = "VKD3D_CONFIG";
const VKD3D_DEBUG: &str = "VKD3D_DEBUG";

/// Whether a `VKD3D_CONFIG` value asks vkd3d-proton for its fault report: `fault` as a whole option between commas or semicolons, as vkd3d-proton reads it.
pub fn reports_faults(config: &str) -> bool {
    config.split([',', ';']).any(|o| o == "fault")
}

/// The environment's `VKD3D_CONFIG`, with `fault` added when the player turns the fault report on. None when both leave it empty.
pub fn vkd3d_config(fault: bool, env: Lookup) -> Option<(String, String)> {
    let mut value = env(VKD3D_CONFIG).unwrap_or_default();
    if fault && !reports_faults(&value) {
        value = if value.is_empty() { "fault".into() } else { format!("{value},fault") };
    }
    (!value.is_empty()).then(|| (VKD3D_CONFIG.into(), value))
}

/// With the fault report on: the environment's `VKD3D_DEBUG`, else `err`, the level vkd3d-proton writes the report at (GE-Proton sets `none` when nothing is given).
pub fn vkd3d_debug(fault: bool, env: Lookup) -> Option<(String, String)> {
    fault.then(|| (VKD3D_DEBUG.into(), env(VKD3D_DEBUG).filter(|v| !v.is_empty() && v != "none").unwrap_or_else(|| "err".into())))
}

/// Whether a run had vkd3d-proton's fault report on, by the switch or the player's own `VKD3D_CONFIG`.
pub fn fault_report_on(settings: &BTreeMap<String, String>) -> bool {
    settings.get(VKD3D_CONFIG).is_some_and(|v| reports_faults(v))
}

/// Whether a run that lost the device went without vkd3d-proton's fault report.
pub fn suggest_fault_report(device_lost: bool, settings: &BTreeMap<String, String>) -> bool {
    device_lost && !fault_report_on(settings)
}

/// The most Xid lines a session keeps: one fault can log one for every part of the card.
pub const XID_MOST: usize = 10;

/// The NVIDIA driver's Xid lines in `journalctl -k` output, the first [`XID_MOST`] with [`hide_process`], and how many more there were.
pub fn xid_lines(journal: &str) -> (Vec<String>, u32) {
    let mut all = journal.lines().filter(|l| l.contains("NVRM: Xid ("));
    let first = all.by_ref().take(XID_MOST).map(|l| hide_process(l.trim_end())).collect();
    (first, all.count() as u32)
}

/// An Xid line with the values of `pid=` and `name=` hidden: the process that hit the fault can be any
/// program, not only the game. A value runs to the next `, `, the last one to the end of the line.
pub fn hide_process(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = ["pid=", "name="].iter().filter_map(|k| rest.find(k).map(|i| i + k.len())).min() {
        out.push_str(&rest[..at]);
        out.push_str("<hidden>");
        rest = rest[at..].find(", ").map_or("", |end| &rest[at + end..]);
    }
    out + rest
}

/// A scope's name in the desktop's form `app-<desktop entry, dashes escaped>-<random>`, unique by
/// the launcher's process and the time.
pub fn scope_unit(pid: u32, nanos: u128) -> String {
    format!("app-victory\\x2dsuspect-{pid:x}_{nanos:x}")
}

/// `systemd-run`'s arguments to start a program in a new scope of the user's session. Without
/// `--expand-environment=no` it would replace `$` in the program's arguments.
pub fn scope_args(unit: &str) -> Vec<String> {
    ["--user", "--scope", "--collect", "--quiet", "--expand-environment=no", "--unit", unit, "--"].map(String::from).to_vec()
}

/// The driver version in `/proc/driver/nvidia/version` ("NVRM version: ... 580.95.05 ...").
pub fn nvidia_driver(file: &str) -> Option<String> {
    let line = file.lines().find_map(|l| l.strip_prefix("NVRM version:"))?;
    let version = |w: &&str| w.contains('.') && w.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    line.split_whitespace().find(version).map(str::to_string)
}

/// A Proton build: its `version` file ("<time> <name>"), else its folder's name.
pub fn proton_build(version_file: Option<&str>, folder: &str) -> String {
    version_file.map(str::trim).filter(|v| !v.is_empty()).unwrap_or(folder).to_string()
}

/// The Proton prefix in the launcher's data folder.
pub fn wine_prefix(root: &Path) -> PathBuf {
    root.join("proton")
}

/// The game's own NVIDIA shader cache, where Proton's `PROTON_LOCAL_SHADER_CACHE=1` puts it too (umu sets `STEAM_COMPAT_SHADER_PATH` to `<prefix>/shadercache`): any NVIDIA program trims the shared `GLCache` to its size limit.
pub fn driver_cache(prefix: &Path) -> PathBuf {
    prefix.join("shadercache").join("nvidiav1")
}

/// The game's driver cache folder the launcher looks after: none when the player set `__GL_SHADER_DISK_CACHE_PATH` to a folder of their own.
pub fn own_driver_cache(prefix: &Path, env: Lookup) -> Option<PathBuf> {
    env("__GL_SHADER_DISK_CACHE_PATH").is_none_or(|v| v.is_empty()).then(|| driver_cache(prefix))
}

/// The size at which a driver cache `.bin` is full: the driver's index holds 32-bit offsets, so the driver never finds again what it adds to a file this large, and the launcher empties the folder before a start.
pub const DRIVER_CACHE_FILE_LIMIT: u64 = 1 << 32;

/// What `umu-run` and Proton need to start the engine, the same for every start of a version.
pub fn wine_env(w: &WineStart, env: Lookup) -> Vec<(String, String)> {
    let inherited = |k: &str| env(k).filter(|v| !v.is_empty());
    let text = |p: &Path| p.display().to_string();
    let overrides = inherited("WINEDLLOVERRIDES").map_or_else(String::new, |v| format!("{v};"));
    let mut out: Vec<(String, String)> = vec![
        ("WINEPREFIX".into(), text(w.prefix)),
        ("GAMEID".into(), inherited("GAMEID").unwrap_or_else(|| "umu-default".into())),
        ("PROTONPATH".into(), text(w.proton)),
        ("PROTON_ENABLE_NVAPI".into(), "1".into()),
        ("WINEDLLOVERRIDES".into(), format!("{overrides}d3dcompiler_47=n")),
        ("STEAM_COMPAT_INSTALL_PATH".into(), text(w.install)),
        // Xalia shares the engine's driver cache key and can take its cache file: the engine then compiles every shader again.
        ("PROTON_USE_XALIA".into(), inherited("PROTON_USE_XALIA").unwrap_or_else(|| "0".into())),
    ];
    if let Some(cache) = own_driver_cache(w.prefix, env) {
        out.push(("__GL_SHADER_DISK_CACHE_PATH".into(), text(&cache)));
        out.push(("__GL_SHADER_DISK_CACHE_APP_NAME".into(), "steamapp_shader_cache".into()));
        out.push(("__GL_SHADER_DISK_CACHE_SIZE".into(), "10737418240".into()));
    }
    let rw = exposed(w.folders, env("PRESSURE_VESSEL_FILESYSTEMS_RW").as_deref());
    if !rw.is_empty() {
        out.push(("PRESSURE_VESSEL_FILESYSTEMS_RW".into(), rw));
    }
    if let Some(card) = w.card {
        out.push(("DXVK_FILTER_DEVICE_NAME".into(), card.into()));
        out.push(("VKD3D_FILTER_DEVICE_NAME".into(), card.into()));
    }
    out
}

/// `/proc/<pid>/cmdline`: the arguments, split at NUL.
pub fn command_words(cmdline: &[u8]) -> Vec<String> {
    let body = cmdline.strip_suffix(&[0]).unwrap_or(cmdline);
    if body.is_empty() {
        return Vec::new();
    }
    body.split(|&b| b == 0).map(|w| String::from_utf8_lossy(w).into_owned()).collect()
}

/// A program's file name in lower case, from a Linux path or Wine's `Z:\` one.
pub fn program_name(argv0: &str) -> String {
    argv0.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase()
}

/// The engines preparing among `procs` (pid, arguments): Proton's own programs name the engine
/// in their arguments, the engine alone has it as its program.
pub fn prepare_pids(procs: &[(u32, Vec<String>)], exe: &str) -> Vec<u32> {
    procs.iter().filter(|(_, argv)| argv.first().is_some_and(|a| program_name(a) == exe) && argv.get(1).is_some_and(|a| a == "prepare")).map(|(pid, _)| *pid).collect()
}

/// `PPid` of `/proc/<pid>/status`.
pub fn parse_ppid(status: &str) -> Option<u32> {
    status.lines().find_map(|l| l.strip_prefix("PPid:")?.trim().parse().ok())
}

/// Every process below `root` in a list of (pid, parent pid).
pub fn descendants(parents: &[(u32, u32)], root: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut open = vec![root];
    while let Some(parent) = open.pop() {
        for &(pid, _) in parents.iter().filter(|(pid, pp)| *pp == parent && *pid != root) {
            if !out.contains(&pid) {
                out.push(pid);
                open.push(pid);
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VkGpu {
    pub name: String,
    pub vendor: u32,
    pub device: u32,
    pub cpu: bool,
    pub driver_info: String,
}

fn hex_id(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

/// The cards `vulkaninfo --summary` lists (`GPU0:` blocks of `key = value` lines).
pub fn parse_vulkaninfo(text: &str) -> Vec<VkGpu> {
    let mut out: Vec<VkGpu> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(n) = t.strip_prefix("GPU").and_then(|r| r.strip_suffix(':')) {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                out.push(VkGpu::default());
                continue;
            }
        }
        let (Some((key, value)), Some(g)) = (t.split_once('='), out.last_mut()) else { continue };
        let value = value.trim();
        match key.trim() {
            "vendorID" => g.vendor = hex_id(value).unwrap_or(0),
            "deviceID" => g.device = hex_id(value).unwrap_or(0),
            "deviceName" => g.name = value.to_string(),
            "deviceType" => g.cpu = value.contains("CPU"),
            "driverInfo" => g.driver_info = value.to_string(),
            _ => {}
        }
    }
    out.retain(|g| g.vendor != 0);
    out
}

#[derive(Debug, PartialEq)]
pub struct Smi {
    pub name: String,
    pub pci_id: u32,
    pub total_mb: u64,
    pub used_mb: u64,
    pub driver: String,
}

pub const SMI_QUERY: &str = "--query-gpu=name,pci.device_id,memory.total,memory.used,driver_version";

/// `nvidia-smi SMI_QUERY --format=csv,noheader,nounits`, one card per line.
pub fn parse_nvidia_smi(text: &str) -> Vec<Smi> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.rsplitn(5, ',').map(str::trim);
            let (driver, used, total, pci, name) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
            Some(Smi { name: name.to_string(), pci_id: hex_id(pci)?, total_mb: total.parse().ok()?, used_mb: used.parse().unwrap_or(0), driver: driver.to_string() })
        })
        .collect()
}

fn nvidia_card(name: &str, vendor: u32, device: u32, driver_info: &str, smi: Option<&Smi>) -> Card {
    let arch = gpu::arch_of(device, name);
    // No Direct3D 12 to ask on Linux, and a card newer than the table has mesh shaders.
    let modern = arch == Arch::Unknown || arch >= Arch::TuringGtx;
    Card {
        name: name.to_string(),
        vendor,
        device,
        vram_mb: smi.map_or(0, |s| s.total_mb),
        budget_mb: smi.map_or(0, |s| s.total_mb.saturating_sub(s.used_mb)),
        driver: smi.map_or_else(|| driver_info.to_string(), |s| s.driver.clone()),
        arch,
        arch_name: arch.name(),
        feature_level_12: modern,
        mesh_shaders: modern,
        ray_tracing: if arch.rtx() { 11 } else { 0 },
        ..Card::default()
    }
}

/// The PC's cards from Vulkan's list, with `nvidia-smi`'s memory and driver for NVIDIA's.
pub fn cards_of(vk: &[VkGpu], smi: &[Smi]) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    if vk.is_empty() {
        for s in smi {
            out.push(Card { index: out.len() as u32, ..nvidia_card(&s.name, s.pci_id & 0xFFFF, s.pci_id >> 16, "", Some(s)) });
        }
        return out;
    }
    let mut used = vec![false; smi.len()];
    let mut seen: Vec<(u32, u32, &str)> = Vec::new();
    for g in vk.iter().filter(|g| !g.cpu) {
        if seen.contains(&(g.vendor, g.device, g.name.as_str())) {
            continue;
        }
        seen.push((g.vendor, g.device, g.name.as_str()));
        let card = if g.vendor == gpu::NVIDIA {
            let id = g.device << 16 | g.vendor;
            let at = (0..smi.len()).find(|&i| !used[i] && smi[i].pci_id == id).or_else(|| used.iter().position(|u| !u));
            if let Some(i) = at {
                used[i] = true;
            }
            nvidia_card(&g.name, g.vendor, g.device, &g.driver_info, at.map(|i| &smi[i]))
        } else {
            Card { name: g.name.clone(), vendor: g.vendor, device: g.device, driver: g.driver_info.clone(), ..Card::default() }
        };
        out.push(Card { index: out.len() as u32, ..card });
    }
    out
}

/// `/proc/meminfo`: (total MiB, available MiB, free swap MiB).
pub fn parse_meminfo(text: &str) -> Option<(u64, u64, u64)> {
    let kib = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok());
    Some((kib("MemTotal")? >> 10, kib("MemAvailable")? >> 10, kib("SwapFree").unwrap_or(0) >> 10))
}

/// `model name` of the first processor in `/proc/cpuinfo`.
pub fn parse_cpu_name(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix("model name")?.split_once(':').map(|(_, v)| v.trim().to_string()))
}

/// (physical cores, logical processors) from `/proc/cpuinfo`: cores are the distinct
/// (`physical id`, `core id`) pairs, else the logical count.
pub fn parse_cpu_counts(text: &str) -> (u32, u32) {
    let mut threads = 0u32;
    let mut cores = std::collections::BTreeSet::new();
    let (mut package, mut core) = (None::<String>, None::<String>);
    let mut flush = |package: &mut Option<String>, core: &mut Option<String>| {
        if let Some(c) = core.take() {
            cores.insert((package.take().unwrap_or_default(), c));
        }
        *package = None;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            flush(&mut package, &mut core);
            continue;
        };
        match k.trim() {
            "processor" => threads += 1,
            "physical id" => package = Some(v.trim().to_string()),
            "core id" => core = Some(v.trim().to_string()),
            _ => {}
        }
    }
    flush(&mut package, &mut core);
    (if cores.is_empty() { threads } else { cores.len() as u32 }, threads)
}

/// The primary output's current mode in `xrandr --current`, else the first current mode: (width,
/// height, refresh Hz).
pub fn parse_xrandr_mode(text: &str) -> Option<(u32, u32, u32)> {
    let starred = |l: &str| -> Option<(u32, u32, u32)> {
        let (size, rest) = l.trim_start().split_once(char::is_whitespace)?;
        let (w, h) = size.split_once('x')?;
        let (w, h): (u32, u32) = (w.parse().ok()?, h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?);
        let rate = rest.split_whitespace().find(|f| f.contains('*'))?;
        let hz: f64 = rate.trim_matches(|c| c == '*' || c == '+').parse().ok()?;
        Some((w, h, hz.round() as u32))
    };
    let (mut first, mut primary) = (None, false);
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            primary = line.split('(').next().unwrap_or_default().split_whitespace().any(|w| w == "primary");
        } else if let Some(mode) = starred(line) {
            if primary {
                return Some(mode);
            }
            first = first.or(Some(mode));
        }
    }
    first
}

/// A connector's `status` and `modes` under `/sys/class/drm`: its first (preferred) mode.
pub fn parse_drm_mode(status: &str, modes: &str) -> Option<(u32, u32)> {
    if status.trim() != "connected" {
        return None;
    }
    let (w, h) = modes.lines().next()?.trim().split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn should_use_xdg_homes_then_the_home_folder() {
        let env = env_of(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "/data")]);
        assert_eq!(data_home(&env), Some(PathBuf::from("/data")));
        assert_eq!(cache_home(&env), Some(PathBuf::from("/home/a/.cache")));
        assert_eq!(config_home(&env), Some(PathBuf::from("/home/a/.config")));
        assert_eq!(data_home(&env_of(&[("HOME", "/home/a"), ("XDG_DATA_HOME", "data")])), Some(PathBuf::from("/home/a/.local/share")));
        assert_eq!(data_home(&env_of(&[("HOME", "home")])), None);
    }

    #[test]
    fn should_find_the_documents_folder_the_desktop_names() {
        let env = env_of(&[("HOME", "/home/a")]);
        assert_eq!(documents(&env, Some("# x\nXDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\n")), Some(PathBuf::from("/home/a/Documentos")));
        assert_eq!(documents(&env, Some("XDG_DOCUMENTS_DIR=\"/data/docs\"\n")), Some(PathBuf::from("/data/docs")));
        assert_eq!(documents(&env, Some("XDG_DOCUMENTS_DIR=\"$HOME/\"\n")), Some(PathBuf::from("/home/a/Documents")));
        assert_eq!(documents(&env, None), Some(PathBuf::from("/home/a/Documents")));
        assert_eq!(documents(&env_of(&[]), None), None);
    }

    #[test]
    fn should_take_the_language_from_the_locale() {
        assert_eq!(lang_of(&env_of(&[("LANG", "es_ES.UTF-8")])), "es");
        assert_eq!(lang_of(&env_of(&[("LC_ALL", ""), ("LC_MESSAGES", "es_MX.UTF-8"), ("LANG", "en_GB.UTF-8")])), "es");
        assert_eq!(lang_of(&env_of(&[("LC_ALL", "C"), ("LANG", "es_ES.UTF-8")])), "en");
        assert_eq!(lang_of(&env_of(&[])), "en");
        assert_eq!(lang_of(&env_of(&[("LANG", "zh_CN.UTF-8")])), "zh");
        assert_eq!(lang_of(&env_of(&[("LC_MESSAGES", "pt_BR.UTF-8")])), "pt");
        assert_eq!(lang_of(&env_of(&[("LANG", "de_DE@euro")])), "de");
        assert_eq!(lang_of(&env_of(&[("LANG", "C.UTF-8")])), "en");
        assert_eq!(lang_of(&env_of(&[("LANG", "nl_NL.UTF-8")])), "en");
    }

    #[test]
    fn should_read_the_utc_offset_and_the_free_space() {
        assert_eq!(parse_utc_offset("+0200\n"), Some(7_200));
        assert_eq!(parse_utc_offset("-0530"), Some(-19_800));
        assert_eq!(parse_utc_offset("+02"), None);
        let df = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/mapper/luks-x 3906475828 2706704432 1197798096 70% /home\n";
        assert_eq!(parse_df_free_gb(df), Some(1_142));
        assert_eq!(parse_df_free_gb("Filesystem 1024-blocks Used Available Capacity Mounted on\n"), None);
    }

    const VK: &str = "Devices:\n========\nGPU0:\n\tdriverVersion      = 620.85.2.0\n\tvendorID           = 0x10de\n\tdeviceID           = 0x2c05\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdeviceName         = NVIDIA GeForce RTX 5070 Ti\n\tdriverInfo         = 620.85.02\nGPU1:\n\tvendorID           = 0x1002\n\tdeviceID           = 0x164e\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n\tdeviceName         = AMD Ryzen 9 7900X 12-Core Processor (RADV RAPHAEL_MENDOCINO)\n\tdriverInfo         = Mesa 26.3.2-arch3.2\nGPU2:\n\tvendorID           = 0x10005\n\tdeviceID           = 0x0000\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_CPU\n\tdeviceName         = llvmpipe (LLVM 21.1.0, 256 bits)\n\tdriverInfo         = Mesa 26.3.2\n";
    const SMI: &str = "NVIDIA GeForce RTX 5070 Ti, 0x2C0510DE, 16303, 14972, 620.85.02\n";
    const CPUINFO: &str = "processor\t: 0\nmodel name\t: AMD Ryzen 9 7900X 12-Core Processor\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 9 7900X 12-Core Processor\nphysical id\t: 0\ncore id\t\t: 1\n\nprocessor\t: 2\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 3\nphysical id\t: 0\ncore id\t\t: 1\n";
    const XRANDR: &str = "Screen 0: minimum 16 x 16, current 3840 x 2160, maximum 32767 x 32767\nDP-1 connected 3840x2160+0+0 (normal left inverted right x axis y axis) 600mm x 340mm\n   3840x2160    143.92*+\n   2560x1440    143.87  \n";

    #[test]
    fn should_read_vulkaninfo() {
        let g = parse_vulkaninfo(VK);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0], VkGpu { name: "NVIDIA GeForce RTX 5070 Ti".into(), vendor: 0x10de, device: 0x2c05, cpu: false, driver_info: "620.85.02".into() });
        assert_eq!((g[1].vendor, g[1].device, g[1].driver_info.as_str()), (0x1002, 0x164e, "Mesa 26.3.2-arch3.2"));
        assert!(g[2].cpu);
    }

    #[test]
    fn should_read_nvidia_smi() {
        let s = parse_nvidia_smi(&format!("{SMI}No devices were found\n"));
        assert_eq!(s, [Smi { name: "NVIDIA GeForce RTX 5070 Ti".into(), pci_id: 0x2C05_10DE, total_mb: 16_303, used_mb: 14_972, driver: "620.85.02".into() }]);
    }

    #[test]
    fn should_make_the_cards_of_vulkan_and_nvidia_smi() {
        use crate::gpu::Arch;
        let cards = cards_of(&parse_vulkaninfo(VK), &parse_nvidia_smi(SMI));
        assert_eq!(cards.len(), 2, "a software renderer is not a card");
        let n = &cards[0];
        assert_eq!((n.vram_mb, n.budget_mb, n.driver.as_str(), n.arch, n.arch_name, n.ray_tracing), (16_303, 1_331, "620.85.02", Arch::Blackwell, "Blackwell", 11));
        assert!(n.feature_level_12 && n.mesh_shaders);
        assert_eq!((cards[1].vendor, cards[1].vram_mb, cards[1].index, cards[1].driver.as_str()), (0x1002, 0, 1, "Mesa 26.3.2-arch3.2"));
        let alone = cards_of(&[], &parse_nvidia_smi(SMI));
        assert_eq!((alone[0].vendor, alone[0].device, alone[0].name.as_str()), (0x10DE, 0x2C05, "NVIDIA GeForce RTX 5070 Ti"));
        let newer = cards_of(&[VkGpu { name: "NVIDIA GeForce X 100".into(), vendor: 0x10de, device: 0x3100, ..VkGpu::default() }], &[]);
        assert!(newer[0].arch == Arch::Unknown && newer[0].mesh_shaders);
    }

    #[test]
    fn should_read_memory_processor_and_screen() {
        let mem = "MemTotal:       32768000 kB\nMemFree:  1 kB\nMemAvailable:   20480000 kB\nSwapFree:        8388608 kB\n";
        assert_eq!(parse_meminfo(mem), Some((32_000, 20_000, 8_192)));
        assert_eq!(parse_cpu_name(CPUINFO).as_deref(), Some("AMD Ryzen 9 7900X 12-Core Processor"));
        assert_eq!(parse_cpu_counts(CPUINFO), (2, 4));
        assert_eq!(parse_xrandr_mode(XRANDR), Some((3840, 2160, 144)));
        assert_eq!(parse_drm_mode("connected\n", "3840x2160\n2560x1440\n"), Some((3840, 2160)));
        assert_eq!(parse_drm_mode("disconnected\n", "3840x2160\n"), None);
        assert_eq!(parse_drm_mode("connected\n", ""), None);
    }

    #[test]
    fn should_read_the_mode_of_the_primary_output_else_the_first_current_mode() {
        let two = "Screen 0: minimum 8 x 8, current 6400 x 2160, maximum 32767 x 32767\nHDMI-0 connected 2560x1440+0+0 (normal left inverted right x axis y axis) 597mm x 336mm\n   2560x1440     59.95*+\n   1920x1080     60.00    59.94  \nDP-0 disconnected (normal left inverted right x axis y axis)\nDP-1 connected (normal left inverted right x axis y axis)\n   1920x1080     60.00 +  50.00  \nDP-2 connected primary 3840x2160+2560+0 (normal left inverted right x axis y axis) 600mm x 340mm\n   3840x2160     60.00 + 143.99*  119.98  \n   2560x1440    143.97  \n";
        assert_eq!(parse_xrandr_mode(two), Some((3840, 2160, 144)));
        assert_eq!(parse_xrandr_mode(&two.replace(" primary", "")), Some((2560, 1440, 60)));
        assert_eq!(parse_xrandr_mode(&two.replace(" primary", "").replace("DP-1 connected", "DP-1 connected primary")), Some((2560, 1440, 60)), "a primary output that is off");
        assert_eq!(parse_xrandr_mode(&two.replace("3840x2160+2560+0", "2160x3840+2560+0 left")), Some((3840, 2160, 144)), "a turned output gives its mode unturned");
        let off = "Screen 0: minimum 8 x 8, current 1920 x 1080, maximum 32767 x 32767\nDP-1 disconnected (normal left inverted right x axis y axis)\n  1920x1080_60.00 (0x4a) 173.000MHz -HSync +VSync\n        h: width  1920 start 2048 end 2248 total 2576 skew    0 clock  67.16KHz\n        v: height 1080 start 1083 end 1088 total 1120           clock  59.96Hz\n";
        assert_eq!(parse_xrandr_mode(off), None);
    }

    #[test]
    fn should_name_linux_paths_as_wine_does() {
        assert_eq!(wine_path("/home/a/Games/The Game/game/"), r"Z:\home\a\Games\The Game\game");
        assert_eq!(wine_path("/a//b/./c"), r"Z:\a\b\c");
        assert_eq!(wine_path("/"), r"Z:\");
        assert!(wine_nameable("/home/a/The Game"));
        for bad in ["/media/a:b", r"/home/a\b", "/home/a\nb", "/home/a\rb", "relative/x", ""] {
            assert!(!wine_nameable(bad), "{bad:?}");
        }
    }

    #[test]
    fn should_read_ge_proton_versions() {
        assert_eq!(ge_version("GE-Proton11-19-x86_64"), Some((11, 19)));
        assert_eq!(ge_version("GE-Proton11-16"), Some((11, 16)));
        assert_eq!(ge_version("GE-Proton10-30.1"), Some((10, 30)));
        assert_eq!(ge_version("GE-Proton11-16x"), None);
        assert_eq!(ge_version("Proton-CachyOS Latest"), None);
    }

    fn ge_of(paths: &[&str]) -> Vec<(PathBuf, String)> {
        paths.iter().map(|p| (PathBuf::from(p), p.rsplit('/').next().unwrap().to_string())).collect()
    }

    #[test]
    fn should_choose_proton_as_bogdy_does() {
        let experimental = Path::new("/s/Proton - Experimental");
        let ge = ge_of(&["/s/GE-Proton10-30", "/s/GE-Proton11-19-x86_64", "/s/GE-Proton11-2"]);
        assert_eq!(choose_proton(&ge, Some(experimental)).unwrap().name, "GE-Proton11-19-x86_64");
        let old = ge_of(&["/s/GE-Proton10-30"]);
        assert_eq!(choose_proton(&old, Some(experimental)), Some(ProtonPick { path: experimental.into(), name: "Proton - Experimental".into(), old: false }));
        assert!(choose_proton(&old, None).unwrap().old);
        assert_eq!(choose_proton(&[], None), None);
    }

    #[test]
    fn should_name_a_ge_proton_by_its_version_file_and_prefer_the_first_of_one_version() {
        let ge = vec![(PathBuf::from("/a/proton-ge-custom"), "GE-Proton11-19".to_string()), (PathBuf::from("/b/GE-Proton11-19"), "GE-Proton11-19".to_string())];
        assert_eq!(choose_proton(&ge, None), Some(ProtonPick { path: "/a/proton-ge-custom".into(), name: "GE-Proton11-19".into(), old: false }));
        let older = vec![(PathBuf::from("/a/GE-Proton10-30"), "GE-Proton10-30".to_string()), (PathBuf::from("/b/GE-Proton10-30"), "GE-Proton10-30".to_string())];
        assert_eq!(choose_proton(&older, None).unwrap().path, PathBuf::from("/a/GE-Proton10-30"));
    }

    #[test]
    fn should_know_a_ge_proton_by_its_folder_else_by_its_version_file() {
        assert_eq!(ge_name("GE-Proton11-19-x86_64", Some("1797275376 GE-Proton11-19\n")).as_deref(), Some("GE-Proton11-19-x86_64"));
        assert_eq!(ge_name("proton-ge-custom", Some("1797275376 GE-Proton11-19\n")).as_deref(), Some("GE-Proton11-19"));
        assert_eq!(ge_name("proton-ge-custom", Some("GE-Proton11-19")).as_deref(), Some("GE-Proton11-19"));
        assert_eq!(ge_name("proton-ge-custom", None), None);
        assert_eq!(ge_name("proton-cachyos", Some("1797275376 proton-cachyos-10.0-20261201\n")), None);
        assert_eq!(ge_name("Proton - Experimental", Some("1797275376 experimental-10.0-20261201\n")), None);
    }

    #[test]
    fn should_look_for_steam_where_steam_lives() {
        let want = [
            "/home/a/.local/share/Steam",
            "/home/a/.steam/root",
            "/home/a/.var/app/com.valvesoftware.Steam/.local/share/Steam",
            "/home/a/snap/steam/common/.local/share/Steam",
            "/usr/share/steam",
        ]
        .map(PathBuf::from);
        assert_eq!(steam_roots(&env_of(&[("HOME", "/home/a")])), want);
    }

    #[test]
    fn should_read_the_libraries_steam_lists() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/a/.local/share/Steam\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"228980\"\t\t\"0\"\n\t\t}\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/mnt/games/Steam \\\"Library\\\" \\\\ 2\"\n\t}\n\t\"2\"\n\t{\n\t\t\"path\"\t\t\"games\"\n\t}\n}\n";
        assert_eq!(library_paths(vdf), [PathBuf::from("/home/a/.local/share/Steam"), PathBuf::from(r#"/mnt/games/Steam "Library" \ 2"#)]);
        assert!(library_paths("").is_empty());
    }

    #[test]
    fn should_know_the_lines_the_engine_printed() {
        assert!(engine_line(b"\x1b[2m2026-12-19T02:45:56.765165Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mbogdy\x1b[0m\x1b[2m:\x1b[0m start\n"));
        assert!(engine_line(b"2026-12-19T02:45:56.765183Z  INFO bogdy: start\n"));
        assert!(engine_line(b"2026-12-19T02:45:56+02:00 WARN x"));
        for other in [
            b"INFO: umu-launcher version 1.2.9 (3.12.8 (main, Dec  3 2026, 00:00:00) [GCC 14.2.1])\n".as_slice(),
            b"ProtonFixes[12345] INFO: Running protonfix on unknown/non-steam game\n",
            b"Proton: Upgrading prefix from None to GE-Proton11-19 (/home/a/.local/share/x/pfx/)\n",
            b"0024:fixme:ntdll:NtQuerySystemInformation info_class SYSTEM_PERFORMANCE_INFORMATION\n",
            b"0128:err:module:import_dll Library \xff\xfe.dll not found\n",
            b"thread 'main' panicked at src/main.rs:1:2:\n",
            b"\x1b[2m\n",
            b"2026-12-19 02:45:56 not rfc 3339\n",
            b"2026-12-19T02:45:56.Z\n",
            b"",
        ] {
            assert!(!engine_line(other), "{}", String::from_utf8_lossy(other));
        }
    }

    #[test]
    fn should_take_the_engine_report_that_goes_on_below_its_line_and_nothing_else() {
        let printed: [&[u8]; 17] = [
            b"  indented before any line of the engine\n",
            b"\x1b[2m2026-12-19T23:48:01.123456Z\x1b[0m \x1b[31mERROR\x1b[0m \x1b[2mbogdy_gpu::host\x1b[0m\x1b[2m:\x1b[0m queue: device removed: 0x887A0006\n",
            b"  removal summary: reason 0x887A0006 DXGI_ERROR_DEVICE_HUNG\n",
            b"  the seconds before:\n",
            b"  -15 s: 41.2 fps, 24.3 ms a frame, card busy 97%, waiting for it 0.4 ms\n",
            b"  -1 s: 0.0 fps, 0.0 ms a frame, card busy 0%, waiting for it 0.0 ms; no debug layer messages\n",
            b"85459.020:01a4:01a8:info:vkd3d-proton:d3d12_device_report_fault: Device lost observed\n",
            b"  1 0x000000014000abcd in victory-suspect (+0xabcd)\n",
            b"2026-12-19T23:48:07.000001Z ERROR bogdy_gpu::host: device removal: the process ends in 6 s\n",
            b"wine: Unhandled page fault on read access to 0000000000000000\n",
            b"2026-12-19T23:48:08Z  INFO bogdy: exit\n",
            b" rip:000000014000abcd rsp:000000000011f8a0\n",
            b"2026-12-19T23:48:08Z  INFO bogdy: exit\n",
            b"\tat a tab\n",
            b"2026-12-19T23:48:08Z  INFO bogdy: exit\n",
            b"\n",
            b"  after an empty line\n",
        ];
        let mut engine = false;
        let kept: Vec<&[u8]> = printed
            .into_iter()
            .filter(|line| {
                engine = engine_part(line, engine);
                !engine
            })
            .collect();
        let want = [0, 6, 7, 9, 11, 13, 15, 16].map(|i| printed[i]);
        assert_eq!(String::from_utf8_lossy(&kept.concat()), String::from_utf8_lossy(&want.concat()));
    }

    #[test]
    fn should_expose_only_folders_the_container_does_not_see() {
        let p = Path::new;
        let got = exposed(&[p("/home/a/x"), p("/mnt/games/game"), p("/run/media/a/disk"), p("/run/user/1000"), p("/mnt/games/game"), p("/")], None);
        assert_eq!(got, "/mnt/games/game:/run/media/a/disk");
        assert_eq!(exposed(&[p("/mnt/x")], Some("/opt/y")), "/opt/y:/mnt/x");
        assert_eq!(exposed(&[p("/mnt/x")], Some("/mnt/x")), "/mnt/x");
        assert_eq!(exposed(&[p("/home/a")], Some("")), "");
        assert_eq!(exposed(&[p(""), p("games")], None), "", "only absolute folders");
        assert_eq!(exposed(&[p("/mnt/a:b")], None), "", "the list is split at colons");
    }

    #[test]
    fn should_set_up_proton_for_the_engine() {
        let p = Path::new;
        let w = WineStart {
            prefix: p("/home/a/.local/share/VIctorySuspect/proton"),
            proton: p("/home/a/.local/share/Steam/compatibilitytools.d/GE-Proton11-19-x86_64"),
            install: p("/home/a/.local/share/VIctorySuspect/versions/v1.0.0"),
            card: Some("NVIDIA GeForce RTX 5070 Ti"),
            folders: &[p("/home/a/x"), p("/mnt/games/game")],
        };
        let got: std::collections::BTreeMap<String, String> = wine_env(&w, &env_of(&[("WINEDLLOVERRIDES", "dxgi=n,b")])).into_iter().collect();
        assert_eq!(got["WINEPREFIX"], "/home/a/.local/share/VIctorySuspect/proton");
        assert_eq!(got["GAMEID"], "umu-default");
        assert_eq!(got["PROTONPATH"], "/home/a/.local/share/Steam/compatibilitytools.d/GE-Proton11-19-x86_64");
        assert_eq!(got["PROTON_ENABLE_NVAPI"], "1");
        assert_eq!(got["WINEDLLOVERRIDES"], "dxgi=n,b;d3dcompiler_47=n");
        assert_eq!(got["STEAM_COMPAT_INSTALL_PATH"], "/home/a/.local/share/VIctorySuspect/versions/v1.0.0");
        assert_eq!(got["PRESSURE_VESSEL_FILESYSTEMS_RW"], "/mnt/games/game");
        assert_eq!(got["DXVK_FILTER_DEVICE_NAME"], "NVIDIA GeForce RTX 5070 Ti");
        assert_eq!(got["VKD3D_FILTER_DEVICE_NAME"], "NVIDIA GeForce RTX 5070 Ti");
        assert_eq!(got["PROTON_USE_XALIA"], "0");
        assert_eq!(p(got["__GL_SHADER_DISK_CACHE_PATH"].as_str()), p("/home/a/.local/share/VIctorySuspect/proton/shadercache/nvidiav1"));
        assert_eq!(got["__GL_SHADER_DISK_CACHE_APP_NAME"], "steamapp_shader_cache");
        assert_eq!(got["__GL_SHADER_DISK_CACHE_SIZE"], "10737418240");
        assert_eq!(got.len(), 13);
        let plain: std::collections::BTreeMap<String, String> = wine_env(&WineStart { card: None, folders: &[], ..w }, &env_of(&[("GAMEID", "umu-1234")])).into_iter().collect();
        assert_eq!((plain["GAMEID"].as_str(), plain["WINEDLLOVERRIDES"].as_str()), ("umu-1234", "d3dcompiler_47=n"));
        assert!(!plain.contains_key("PRESSURE_VESSEL_FILESYSTEMS_RW") && !plain.contains_key("DXVK_FILTER_DEVICE_NAME") && !plain.contains_key("VKD3D_FILTER_DEVICE_NAME"));
    }

    #[test]
    fn should_give_the_engine_its_own_driver_cache_and_no_xalia_unless_the_player_set_them() {
        let p = Path::new;
        let w = WineStart { prefix: p("/home/a/proton"), proton: p("/p"), install: p("/v"), card: None, folders: &[] };
        let got = |env: &[(&str, &str)]| -> std::collections::BTreeMap<String, String> { wine_env(&w, &env_of(env)).into_iter().collect() };
        assert_eq!(driver_cache(&wine_prefix(p("/home/a"))), p("/home/a/proton/shadercache/nvidiav1"));
        let own = got(&[("__GL_SHADER_DISK_CACHE_PATH", "/home/a/glcache"), ("PROTON_USE_XALIA", "1")]);
        assert!(["__GL_SHADER_DISK_CACHE_PATH", "__GL_SHADER_DISK_CACHE_APP_NAME", "__GL_SHADER_DISK_CACHE_SIZE"].iter().all(|k| !own.contains_key(*k)), "the player's folder, with the driver's own name and limit");
        assert_eq!(own["PROTON_USE_XALIA"], "1");
        let empty = got(&[("__GL_SHADER_DISK_CACHE_PATH", ""), ("PROTON_USE_XALIA", "")]);
        assert_eq!((p(empty["__GL_SHADER_DISK_CACHE_PATH"].as_str()), empty["PROTON_USE_XALIA"].as_str()), (p("/home/a/proton/shadercache/nvidiav1"), "0"));
    }

    #[test]
    fn should_own_the_driver_cache_folder_only_where_the_engine_gets_it() {
        let p = Path::new;
        let w = WineStart { prefix: p("/home/a/proton"), proton: p("/p"), install: p("/v"), card: None, folders: &[] };
        let cases: [(&[(&str, &str)], bool); 3] = [(&[], true), (&[("__GL_SHADER_DISK_CACHE_PATH", "")], true), (&[("__GL_SHADER_DISK_CACHE_PATH", "/home/a/glcache")], false)];
        for (pairs, own) in cases {
            let env = env_of(pairs);
            let given = wine_env(&w, &env).into_iter().find(|(k, _)| k == "__GL_SHADER_DISK_CACHE_PATH").map(|(_, v)| PathBuf::from(v));
            assert_eq!(own_driver_cache(w.prefix, &env), given, "{pairs:?}");
            assert_eq!(given.is_some(), own, "{pairs:?}");
        }
        assert_eq!(own_driver_cache(p("/home/a/proton"), &env_of(&[])), Some(driver_cache(p("/home/a/proton"))));
    }

    #[test]
    fn should_set_the_descriptor_heap_itself_only_where_proton_turns_the_extension_off() {
        let one = Some(("PROTON_VKD3D_DESCRIPTOR_HEAP".to_string(), "1".to_string()));
        assert_eq!(descriptor_heap(None, true, &env_of(&[])), one);
        assert_eq!(descriptor_heap(None, false, &env_of(&[])), None);
        assert_eq!(descriptor_heap(None, true, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "")])), one);
        assert_eq!(descriptor_heap(None, true, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "0")])).unwrap().1, "0", "the environment's value comes first");
        assert_eq!(descriptor_heap(None, false, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "1")])).unwrap().1, "1", "the environment's value is kept");
    }

    #[test]
    fn should_follow_the_players_choice_of_the_descriptor_heap() {
        assert_eq!(descriptor_heap(Some(false), true, &env_of(&[])), None);
        assert_eq!(descriptor_heap(Some(false), true, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "")])), None);
        assert_eq!(descriptor_heap(Some(true), false, &env_of(&[])), Some(("PROTON_VKD3D_DESCRIPTOR_HEAP".to_string(), "1".to_string())));
        assert_eq!(descriptor_heap(Some(false), true, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "0")])).unwrap().1, "0", "the environment's value is kept");
        assert_eq!(descriptor_heap(Some(true), false, &env_of(&[("PROTON_VKD3D_DESCRIPTOR_HEAP", "0")])).unwrap().1, "1", "the switch wins");
    }

    #[test]
    fn should_tell_a_vkd3d_proton_that_reads_the_descriptor_heap_variable() {
        assert!(reads_descriptor_heap(b"\0Disabling VK_EXT_descriptor_heap on NVIDIA, set PROTON_VKD3D_DESCRIPTOR_HEAP=1 to keep it.\n\0"));
        assert!(!reads_descriptor_heap(b"\0VK_EXT_descriptor_heap enabled (%zu / %zu size, raw uav counter %s).\n\0no_descriptor_heap\0"));
        assert!(!reads_descriptor_heap(b"PROTON_VKD3D_DESCRIPTOR_HEA"));
        assert!(!reads_descriptor_heap(b""));
    }

    #[test]
    fn should_suggest_the_descriptor_heap_after_a_lost_device_without_it() {
        let with = |v: &str| BTreeMap::from([("PROTON_VKD3D_DESCRIPTOR_HEAP".to_string(), v.to_string())]);
        assert!(suggest_descriptor_heap(true, &BTreeMap::new()));
        assert!(suggest_descriptor_heap(true, &with("0")));
        assert!(!suggest_descriptor_heap(true, &with("1")), "already on");
        assert!(!suggest_descriptor_heap(false, &BTreeMap::new()), "no lost device");
    }

    #[test]
    fn should_keep_the_window_off_the_card_unless_the_player_set_the_variable() {
        assert_eq!(window_env(&env_of(&[])), Some(("WEBKIT_DISABLE_DMABUF_RENDERER", "1")));
        for own in ["0", "", "1"] {
            assert_eq!(window_env(&env_of(&[("WEBKIT_DISABLE_DMABUF_RENDERER", own)])), None, "{own:?}");
        }
    }

    #[test]
    fn should_know_the_fault_option_only_by_its_whole_name() {
        for yes in ["fault", "dxr,fault", "fault;no_upload_hvv", "a,fault,b"] {
            assert!(reports_faults(yes), "{yes}");
        }
        for no in ["", "faults", "no_fault", "breadcrumbs", " fault", "fault "] {
            assert!(!reports_faults(no), "{no}");
        }
    }

    #[test]
    fn should_add_fault_to_vkd3d_config_and_keep_the_environments_options() {
        let config = |fault, pairs: &[(&str, &str)]| vkd3d_config(fault, &env_of(pairs));
        let set = |v: &str| Some(("VKD3D_CONFIG".to_string(), v.to_string()));
        assert_eq!(config(false, &[]), None, "the prepare key stays as it was");
        assert_eq!(config(false, &[("VKD3D_CONFIG", "")]), None);
        assert_eq!(config(false, &[("VKD3D_CONFIG", "dxr")]), set("dxr"), "the environment's value is part of the key");
        assert_eq!(config(true, &[]), set("fault"));
        assert_eq!(config(true, &[("VKD3D_CONFIG", "")]), set("fault"));
        assert_eq!(config(true, &[("VKD3D_CONFIG", "dxr")]), set("dxr,fault"));
        assert_eq!(config(true, &[("VKD3D_CONFIG", "dxr;fault")]), set("dxr;fault"), "there already");
        assert_eq!(config(true, &[("VKD3D_CONFIG", "no_fault")]), set("no_fault,fault"));
    }

    #[test]
    fn should_let_vkd3d_proton_write_errors_only_with_the_fault_report_on() {
        let debug = |fault, pairs: &[(&str, &str)]| vkd3d_debug(fault, &env_of(pairs)).map(|(_, v)| v);
        assert_eq!(debug(false, &[]), None);
        assert_eq!(debug(false, &[("VKD3D_DEBUG", "none")]), None, "left as the player set it");
        assert_eq!(debug(true, &[]).as_deref(), Some("err"));
        assert_eq!(debug(true, &[("VKD3D_DEBUG", "")]).as_deref(), Some("err"));
        assert_eq!(debug(true, &[("VKD3D_DEBUG", "none")]).as_deref(), Some("err"), "none would hide the report");
        assert_eq!(debug(true, &[("VKD3D_DEBUG", "warn")]).as_deref(), Some("warn"));
        assert_eq!(vkd3d_debug(true, &env_of(&[])).unwrap().0, "VKD3D_DEBUG");
    }

    #[test]
    fn should_suggest_the_fault_report_after_a_lost_device_without_it() {
        let with = |v: &str| BTreeMap::from([("VKD3D_CONFIG".to_string(), v.to_string())]);
        assert!(suggest_fault_report(true, &BTreeMap::new()));
        assert!(suggest_fault_report(true, &with("dxr")));
        assert!(!suggest_fault_report(true, &with("dxr,fault")), "already on");
        assert!(!suggest_fault_report(false, &BTreeMap::new()), "no lost device");
    }

    const KERNEL: &str = "2026-12-20T00:01:30+02:00 kernel: [UFW BLOCK] IN=enp7s0 OUT= SRC=192.168.2.207 DST=192.168.2.240 LEN=320\n\
        2026-12-20T00:01:33+02:00 kernel: NVRM: Xid (PCI:0000:01:00): 109, pid=1267051, name=main, channel 0x00000016, errorString CTX SWITCH TIMEOUT, Info 0x1c00a\n\
        2026-12-20T00:01:36+02:00 kernel: NVRM: GPU at PCI:0000:01:00: GPU-00000000-0000-0000-0000-000000000000\n\
        2026-12-20T00:01:41+02:00 kernel: NVRM: Xid (PCI:0000:01:00): 31, pid=1267051, name=main, channel 0x00000016, intr 00000000. MMU Fault: ENGINE GRAPHICS GPC3 UNRECOGNIZED_CLIENT faulted @ 0x86278_12415f20. Fault is of type UNRECOGNIZED_FAULT UNRECOGNIZED_ACCESS_TYPE  \n";

    #[test]
    fn should_take_only_the_xid_lines_of_the_kernel_log() {
        let (lines, more) = xid_lines(KERNEL);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "2026-12-20T00:01:33+02:00 kernel: NVRM: Xid (PCI:0000:01:00): 109, pid=<hidden>, name=<hidden>, channel 0x00000016, errorString CTX SWITCH TIMEOUT, Info 0x1c00a");
        assert!(lines[1].ends_with("UNRECOGNIZED_ACCESS_TYPE"), "{}", lines[1]);
        assert_eq!(more, 0);
        assert_eq!(xid_lines(""), (Vec::new(), 0));
        assert_eq!(xid_lines("-- No entries --\n"), (Vec::new(), 0));
    }

    #[test]
    fn should_hide_which_process_an_xid_line_names() {
        assert_eq!(hide_process("Xid (PCI:0000:01:00): 13, pid=776054, name=Isolated Web Co, Graphics Exception"), "Xid (PCI:0000:01:00): 13, pid=<hidden>, name=<hidden>, Graphics Exception");
        assert_eq!(hide_process("Xid (PCI:0000:01:00): 79, pid='<unknown>', name=<unknown>, GPU has fallen off the bus."), "Xid (PCI:0000:01:00): 79, pid=<hidden>, name=<hidden>, GPU has fallen off the bus.");
        assert_eq!(hide_process("Xid (PCI:0000:01:00): 31, pid=42, Ch 00000010"), "Xid (PCI:0000:01:00): 31, pid=<hidden>, Ch 00000010");
        assert_eq!(hide_process("Xid (PCI:0000:01:00): 31, pid=42, name=last"), "Xid (PCI:0000:01:00): 31, pid=<hidden>, name=<hidden>", "a name at the end takes the rest");
        assert_eq!(hide_process("Xid (PCI:0000:01:00): 119, Timeout after 6s"), "Xid (PCI:0000:01:00): 119, Timeout after 6s");
        assert_eq!(hide_process(&hide_process("Xid: 13, pid=1, name=main, x")), "Xid: 13, pid=<hidden>, name=<hidden>, x", "hiding twice changes nothing");
    }

    #[test]
    fn should_keep_the_first_xid_lines_and_count_the_rest() {
        let journal: String = (0..31).map(|n| format!("2026-12-19T15:09:09+02:00 kernel: NVRM: Xid (PCI:0000:01:00): 13, pid=776054, name=main, Graphics Exception {n}\n")).collect();
        let (lines, more) = xid_lines(&journal);
        assert_eq!(lines.len(), XID_MOST);
        assert!(lines[0].ends_with("Graphics Exception 0") && lines[XID_MOST - 1].ends_with(&format!("Graphics Exception {}", XID_MOST - 1)));
        assert_eq!(more as usize, 31 - XID_MOST);
    }

    #[test]
    fn should_start_a_command_in_a_scope_of_its_own_without_expanding_dollars() {
        let unit = scope_unit(4242, 1_797_275_376_000_000_001);
        assert_eq!(unit, "app-victory\\x2dsuspect-1092_18f1346e9e096001");
        assert_ne!(scope_unit(4242, 1_797_275_376_000_000_002), unit);
        assert_eq!(unit.matches('-').count(), 2, "app-<id>-<random>: no dash in the random part");
        assert_eq!(scope_args(&unit), ["--user", "--scope", "--collect", "--quiet", "--expand-environment=no", "--unit", &unit, "--"]);
    }

    #[test]
    fn should_read_the_nvidia_driver_version_of_either_kernel_module() {
        let open = "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.95.05  Release Build  (dvs-builder@U16-I3-A07-1-1)  Thu Sep 25 22:47:51 UTC 2025\nGCC version:  gcc version 15.2.1 (GCC)\n";
        assert_eq!(nvidia_driver(open).as_deref(), Some("580.95.05"));
        let proprietary = "NVRM version: NVIDIA UNIX x86_64 Kernel Module  550.54.14  Thu Feb 22 01:44:30 UTC 2024\n";
        assert_eq!(nvidia_driver(proprietary).as_deref(), Some("550.54.14"));
        assert_eq!(nvidia_driver("GCC version:  gcc version 15.2.1 (GCC)\n"), None);
        assert_eq!(nvidia_driver(""), None);
    }

    #[test]
    fn should_name_the_proton_build_by_its_version_file() {
        assert_eq!(proton_build(Some("1797275376 GE-Proton11-19\n"), "GE-Proton11-19-x86_64"), "1797275376 GE-Proton11-19");
        assert_eq!(proton_build(Some(" \n"), "proton-ge-custom"), "proton-ge-custom");
        assert_eq!(proton_build(None, "proton-ge-custom"), "proton-ge-custom");
    }

    #[test]
    fn should_read_a_command_line_as_proc_has_it() {
        assert_eq!(command_words(b"Z:\\v\\victory-suspect.exe\0prepare\0"), [r"Z:\v\victory-suspect.exe", "prepare"]);
        assert_eq!(command_words(b"a\0\0b\0"), ["a", "", "b"]);
        assert!(command_words(b"").is_empty());
    }

    #[test]
    fn should_follow_the_process_tree() {
        assert_eq!(parse_ppid("Name:\tsh\nState:\tS (sleeping)\nTgid:\t12\nPid:\t12\nPPid:\t7\n"), Some(7));
        assert_eq!(parse_ppid("Name:\tsh\n"), None);
        let tree = [(1, 0), (7, 1), (12, 7), (13, 12), (14, 1), (15, 13)];
        let mut below = descendants(&tree, 7);
        below.sort();
        assert_eq!(below, [12, 13, 15]);
        assert!(descendants(&tree, 14).is_empty());
    }
}
