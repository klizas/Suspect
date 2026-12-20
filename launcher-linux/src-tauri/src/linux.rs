// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Linux build asks of the system: the environment, programs, Proton and processes.

use crate::checks::LinuxFacts;
use crate::engine::{Progress, Start};
use crate::gpu::Pc;
use crate::home::{Config, Home};
use crate::platform::{self, Lookup, ProtonPick, WineStart};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub const COMPILER_DLL: &str = "d3dcompiler_47.dll";
const COMPILER_SHA256: &str = "3e56c1a0867aa04cbca948b3664fcac5d51275865cd044a45a3fd6ce636ee914";
const COMPILER_URL: &str = "https://download.microsoft.com/download/38ab8f6d-3676-4860-ae84-3361308b9d7f/KIT_BUNDLE_WINDOWSSDK_MEDIACREATION/Installers/61d57a7a82309cd161a854a6f4619e52.cab";
const COMPILER_CAB_BYTES: u64 = 9_495_635;
const COMPILER_CAB_SHA256: &str = "d951f1eefc051643ed28a0ba8bee804097bb9d6e7ee309d5c1be04f8272c0486";
const COMPILER_MEMBER: &str = "fil3585cb2ea5db13cc0838f8d06b5c9679";

pub fn env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn find_in_path(path_var: &str, program: &str) -> Option<PathBuf> {
    path_var.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join(program)).find(|p| executable(p))
}

pub fn which(program: &str) -> bool {
    env("PATH").is_some_and(|p| find_in_path(&p, program).is_some())
}

fn is_proton(dir: &Path) -> bool {
    executable(&dir.join("proton"))
}

/// The Proton a start uses: the player's choice, else `PROTONPATH`, else what the Steam folders hold.
pub fn find_proton(env: Lookup, chosen: &str) -> Option<ProtonPick> {
    find_proton_in(&platform::steam_roots(env), env, chosen)
}

fn version_of(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("version")).ok()
}

/// A folder the player or `PROTONPATH` names, when it is a Proton.
fn fixed(p: &str) -> Option<ProtonPick> {
    let path = PathBuf::from(p);
    if !path.is_absolute() || !is_proton(&path) {
        return None;
    }
    let folder = path.file_name()?.to_string_lossy().into_owned();
    let name = platform::ge_name(&folder, version_of(&path).as_deref()).unwrap_or(folder);
    Some(ProtonPick { path, name, old: false })
}

fn find_proton_in(roots: &[PathBuf], env: Lookup, chosen: &str) -> Option<ProtonPick> {
    if !chosen.is_empty() {
        return fixed(chosen);
    }
    // umu also takes a name such as "GE-Proton" here, which it downloads itself.
    if let Some(p) = env("PROTONPATH").filter(|p| Path::new(p).is_absolute()) {
        return fixed(&p);
    }
    let mut ge: Vec<(PathBuf, String)> = Vec::new();
    for root in roots {
        let mut tools: Vec<PathBuf> = std::fs::read_dir(root.join("compatibilitytools.d")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_proton(p)).collect();
        tools.sort();
        for p in tools {
            let folder = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(name) = platform::ge_name(&folder, version_of(&p).as_deref()) {
                ge.push((p, name));
            }
        }
    }
    platform::choose_proton(&ge, experimental_in(roots).as_deref())
}

/// Proton Experimental in a Steam folder or in a library it lists.
fn experimental_in(roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .flat_map(|root| {
            let vdf = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
            std::iter::once(root.clone()).chain(platform::library_paths(&vdf))
        })
        .map(|library| library.join("steamapps/common/Proton - Experimental"))
        .find(|p| is_proton(p))
}

/// What `protonRow` in the window shows.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ProtonView {
    pub found: bool,
    pub name: String,
    pub path: String,
    /// The player chose the folder (`Config::linux_proton`).
    pub chosen: bool,
    pub old: bool,
}

/// The Proton a start uses, or the chosen folder that is no Proton now.
fn proton_view(chosen: &str, found: Option<ProtonPick>) -> ProtonView {
    match found {
        Some(p) => ProtonView { found: true, name: p.name, path: p.path.display().to_string(), chosen: !chosen.is_empty(), old: p.old },
        None => ProtonView { found: false, name: String::new(), path: chosen.to_string(), chosen: !chosen.is_empty(), old: false },
    }
}

pub fn proton_look(cfg: &Config) -> ProtonView {
    proton_view(&cfg.linux_proton, find_proton(&env, &cfg.linux_proton))
}

pub fn proton_set(home: &Home, path: &str) -> Result<ProtonView, String> {
    proton_set_in(home, path, &platform::steam_roots(&env), &env)
}

/// Keeps the player's Proton folder: "" goes back to the automatic choice.
fn proton_set_in(home: &Home, path: &str, roots: &[PathBuf], env: Lookup) -> Result<ProtonView, String> {
    if !path.is_empty() && fixed(path).is_none() {
        return Err("not_proton".into());
    }
    let mut cfg = Config::load(home);
    cfg.linux_proton = path.to_string();
    cfg.save(home)?;
    Ok(proton_view(&cfg.linux_proton, find_proton_in(roots, env, &cfg.linux_proton)))
}

fn rewritten(log: &Path) -> PathBuf {
    let mut name = log.as_os_str().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    name.into()
}

/// Takes the engine's lines out of an ended run's Proton log: the engine's own log holds them, and
/// they push umu's and Proton's lines out of a report. On a failure the file stays as it was.
pub fn drop_engine_lines(log: &Path) {
    use std::io::{BufRead, BufReader, BufWriter, Write};
    let part = rewritten(log);
    let done = (|| -> std::io::Result<()> {
        let mut from = BufReader::new(std::fs::File::open(log)?);
        let mut to = BufWriter::new(std::fs::File::create(&part)?);
        let (mut line, mut engine) = (Vec::new(), false);
        while from.read_until(b'\n', &mut line)? > 0 {
            engine = platform::engine_part(&line, engine);
            if !engine {
                to.write_all(&line)?;
            }
            line.clear();
        }
        to.flush()?;
        to.get_ref().sync_all()?;
        std::fs::rename(&part, log)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

pub fn compiler_file(home: &Home) -> PathBuf {
    home.root.join("linux").join(COMPILER_DLL)
}

pub fn have_compiler(home: &Home) -> bool {
    crate::update::sha256_file(&compiler_file(home)).is_ok_and(|h| h.eq_ignore_ascii_case(COMPILER_SHA256))
}

/// Microsoft's `d3dcompiler_47.dll`, downloaded and unpacked once (Wine's own cannot build the engine's shaders).
pub fn ensure_compiler(home: &Home, say: &dyn Fn(Progress)) -> Result<PathBuf, String> {
    let dll = compiler_file(home);
    if have_compiler(home) {
        return Ok(dll);
    }
    if !which("cabextract") {
        return Err("compiler_failed".into());
    }
    say(Progress { state: "preparing", stage: "compiler", ..Progress::default() });
    let release = crate::update::Release { url: COMPILER_URL.into(), size: COMPILER_CAB_BYTES, sha256: COMPILER_CAB_SHA256.into(), ..Default::default() };
    let cab = tauri::async_runtime::block_on(crate::update::download(home, &release, &|_, _| ()))?;
    let unpacked = unpack_compiler(&cab, &dll);
    let _ = std::fs::remove_file(&cab);
    unpacked.map(|()| dll)
}

fn unpack_compiler(cab: &Path, dll: &Path) -> Result<(), String> {
    let temp = dll.parent().ok_or("compiler_failed")?.join(format!(".compiler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let unpacked = (|| {
        std::fs::create_dir_all(&temp).ok()?;
        let status = Command::new("cabextract").args(["-q", "-L", "-F", COMPILER_MEMBER, "-d"]).arg(&temp).arg(cab).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?;
        let member = temp.join(COMPILER_MEMBER);
        let ours = status.success() && crate::update::sha256_file(&member).is_ok_and(|h| h.eq_ignore_ascii_case(COMPILER_SHA256));
        ours.then(|| std::fs::rename(&member, dll).ok()).flatten()
    })();
    let _ = std::fs::remove_dir_all(&temp);
    unpacked.ok_or_else(|| "compiler_failed".into())
}

/// Copies the compiler beside the engine, through a new file: a running engine may have the old one mapped.
fn place_compiler(dll: &Path, root: &Path) -> Result<(), String> {
    fn failed<E>(_: E) -> String {
        "compiler_failed".into()
    }
    let target = root.join(COMPILER_DLL);
    let want = crate::update::sha256_file(dll).map_err(failed)?;
    if crate::update::sha256_file(&target).is_ok_and(|h| h == want) {
        return Ok(());
    }
    let temp = root.join(format!(".{COMPILER_DLL}-{}", std::process::id()));
    std::fs::copy(dll, &temp).map_err(failed)?;
    std::fs::rename(&temp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        failed(e)
    })
}

/// The folders, then the real folder behind each one that is a link (the container follows no link out).
fn with_real_folders(folders: &[&Path]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = folders.iter().map(|f| f.to_path_buf()).collect();
    for real in folders.iter().filter_map(|f| std::fs::canonicalize(f).ok()) {
        if !out.contains(&real) {
            out.push(real);
        }
    }
    out
}

/// Makes a start ready for Proton: checks what it needs, puts the compiler beside the engine,
/// adds Proton's environment and makes the game's driver cache folder, emptied first when full.
pub fn ready(home: &Home, cfg: &Config, pc: &Pc, start: &mut Start, say: &dyn Fn(Progress)) -> Result<(), String> {
    if !which("umu-run") {
        return Err("no_umu".into());
    }
    let proton = identify(cfg, start).ok_or("no_proton")?;
    let prefix = platform::wine_prefix(&home.root);
    let used = [start.root.as_path(), home.root.as_path(), start.cache.as_path(), Path::new(&cfg.game_dir)];
    if let Some(bad) = used.iter().find(|f| !f.to_str().is_some_and(platform::wine_nameable)) {
        return Err(format!("wine_path:{}", bad.display()));
    }
    let dll = ensure_compiler(home, say)?;
    place_compiler(&dll, &start.root)?;
    let folders = with_real_folders(&[used[0], used[1], used[2], used[3], &prefix]);
    let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    let card = pc.card.as_ref().filter(|_| pc.hybrid).map(|c| c.name.as_str());
    let wine = WineStart { prefix: &prefix, proton: &proton.path, install: &start.root, card, folders: &folders };
    start.env.extend(platform::wine_env(&wine, &env));
    // Only with no engine of ours running: its driver would go on writing to the deleted files.
    if let Some(own) = platform::own_driver_cache(&prefix, &env).filter(|_| crate::engine::running_game() != "suspect") {
        crate::storage::empty_full_driver_cache(&home.root, &own, platform::DRIVER_CACHE_FILE_LIMIT);
    }
    let _ = std::fs::create_dir_all(platform::driver_cache(&prefix));
    Ok(())
}

/// Adds what changes the pipelines under Proton: the descriptor heap and fault report settings, the Proton build and the driver.
pub fn identify(cfg: &Config, start: &mut Start) -> Option<ProtonPick> {
    let proton = find_proton(&env, &cfg.linux_proton)?;
    let nvidia = nvidia_version();
    identify_with(start, &proton, cfg.linux_descriptor_heap, cfg.linux_fault_report, &env, nvidia.as_deref());
    Some(proton)
}

const VKD3D_LIBRARY: &str = "files/lib/wine/vkd3d-proton/x86_64-windows/d3d12core.dll";

/// Whether a start with this Proton runs without VK_EXT_descriptor_heap unless the variable keeps it: NVIDIA's driver, and a vkd3d-proton that reads the variable.
fn turns_heap_off(proton: &Path, nvidia: bool) -> bool {
    nvidia && std::fs::read(proton.join(VKD3D_LIBRARY)).is_ok_and(|library| platform::reads_descriptor_heap(&library))
}

fn nvidia_version() -> Option<String> {
    std::fs::read_to_string("/proc/driver/nvidia/version").ok()
}

/// Whether the descriptor heap setting changes the game on this PC, for the Proton page.
pub fn heap_used(cfg: &Config) -> bool {
    find_proton(&env, &cfg.linux_proton).is_some_and(|proton| turns_heap_off(&proton.path, nvidia_version().is_some()))
}

fn identify_with(start: &mut Start, proton: &ProtonPick, heap: Option<bool>, fault: bool, env: Lookup, nvidia: Option<&str>) {
    let version = std::fs::read_to_string(proton.path.join("version")).ok();
    start.runtime = platform::proton_build(version.as_deref(), &proton.name);
    start.driver = nvidia.and_then(platform::nvidia_driver).unwrap_or_default();
    let turned_off = heap.is_none() && turns_heap_off(&proton.path, nvidia.is_some());
    for (k, v) in [platform::descriptor_heap(heap, turned_off, env), platform::vkd3d_config(fault, env)].into_iter().flatten() {
        start.settings.insert(k.clone(), v.clone());
        start.env.insert(k, v);
    }
    start.env.extend(platform::vkd3d_debug(fault, env));
}

/// The NVIDIA driver's Xid lines the kernel logged from second `since` to the end of second `until` (since 1970), and how many more than [`platform::XID_MOST`]. No lines without `journalctl` or the right to read the kernel's log.
pub fn xid_lines(since: u64, until: u64) -> (Vec<String>, u32) {
    let (since, until) = (format!("--since=@{since}"), format!("--until=@{}", until + 1));
    platform::xid_lines(&output_of("journalctl", &["-k", "-q", "--no-pager", "--no-hostname", "-o", "short-iso", &since, &until]))
}

/// A new scope's name when the user's systemd starts scopes (254 or newer, for
/// `--expand-environment`), else None: the engine then starts in the launcher's cgroup.
pub fn scope() -> Option<String> {
    static WORKS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let unit = || platform::scope_unit(std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    let works = *WORKS.get_or_init(|| which("systemd-run") && starts(Command::new("systemd-run").args(platform::scope_args(&unit())).arg("true")));
    works.then(unit)
}

/// Whether the command exits with 0 within 5 seconds.
fn starts(c: &mut Command) -> bool {
    let Ok(mut child) = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    for _ in 0..50 {
        if let Ok(Some(end)) = child.try_wait() {
            return end.success();
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

struct Proc {
    pid: u32,
    ppid: u32,
    argv: Vec<String>,
}

/// The processes with a command line (a zombie has none).
fn scan() -> Vec<Proc> {
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let argv = platform::command_words(&std::fs::read(e.path().join("cmdline")).ok()?);
            let ppid = std::fs::read_to_string(e.path().join("status")).ok().as_deref().and_then(platform::parse_ppid).unwrap_or(0);
            (!argv.is_empty()).then_some(Proc { pid, ppid, argv })
        })
        .collect()
}

/// The program names of every process, lower case.
pub fn processes() -> Vec<String> {
    scan().iter().map(|p| platform::program_name(&p.argv[0])).collect()
}

/// The preparing engines below `root`. Under Wine the engine runs in pressure-vessel's own
/// session, but still below the `umu-run` that started it.
fn engines_below(root: u32) -> Vec<u32> {
    let all = scan();
    let tree: Vec<(u32, u32)> = all.iter().map(|p| (p.pid, p.ppid)).collect();
    let below = platform::descendants(&tree, root);
    let procs: Vec<(u32, Vec<String>)> = all.into_iter().filter(|p| below.contains(&p.pid)).map(|p| (p.pid, p.argv)).collect();
    platform::prepare_pids(&procs, crate::home::ENGINE_EXE)
}

fn signal(name: &str, pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let _ = Command::new("kill").arg(format!("-{name}")).args(pids.iter().map(u32::to_string)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Ends a cancelled preparation: killing `umu-run` alone leaves the engine running.
pub fn stop_prepare(child: &mut Child) {
    let pids = engines_below(child.id());
    let still = |pids: &[u32]| {
        let now: Vec<(u32, Vec<String>)> = scan().into_iter().filter(|p| pids.contains(&p.pid)).map(|p| (p.pid, p.argv)).collect();
        platform::prepare_pids(&now, crate::home::ENGINE_EXE)
    };
    signal("TERM", &pids);
    let mut left = pids;
    for _ in 0..25 {
        left = still(&left);
        if left.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    signal("KILL", &still(&left));
    for _ in 0..25 {
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn facts(home: &Home, cfg: &Config) -> LinuxFacts {
    LinuxFacts { umu: which("umu-run"), proton: find_proton(&env, &cfg.linux_proton), compiler: have_compiler(home), cabextract: which("cabextract") }
}

/// The program's standard output when it exits with 0, else "".
pub fn output_of(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;
    use std::path::Path;

    fn put(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn should_find_only_executable_programs_in_the_path() {
        let s = Scratch::new("which");
        let bin = s.0.root.join("bin");
        put(&bin.join("umu-run"), 0o755);
        put(&bin.join("cabextract"), 0o644);
        let path = format!("/nonexistent::{}", bin.display());
        assert_eq!(find_in_path(&path, "umu-run"), Some(bin.join("umu-run")));
        assert_eq!(find_in_path(&path, "cabextract"), None);
        assert_eq!(find_in_path("", "umu-run"), None);
    }

    #[test]
    fn should_find_proton_in_the_steam_folders() {
        let s = Scratch::new("proton");
        let steam = s.0.root.join(".local/share/Steam");
        let tools = steam.join("compatibilitytools.d");
        put(&tools.join("GE-Proton10-30/proton"), 0o755);
        put(&tools.join("GE-Proton11-19-x86_64/proton"), 0o755);
        put(&tools.join("GE-Proton12-1/proton"), 0o644);
        put(&tools.join("GE-Proton11-99/readme.txt"), 0o644);
        put(&tools.join("Proton-CachyOS Latest/proton"), 0o755);
        let experimental = steam.join("steamapps/common/Proton - Experimental");
        put(&experimental.join("proton"), 0o755);
        let roots = [s.0.root.join("no-steam"), steam.clone()];
        let env = |_: &str| None;
        assert_eq!(find_proton_in(&roots, &env, "").unwrap().name, "GE-Proton11-19-x86_64");
        assert_eq!(find_proton_in(&roots, &env, &experimental.display().to_string()).unwrap().name, "Proton - Experimental");
        assert_eq!(find_proton_in(&roots, &env, &steam.display().to_string()), None, "a chosen folder without proton is not one");
        assert_eq!(find_proton_in(&roots, &env, "Proton - Experimental"), None, "a chosen folder is a full path");
        let exp = experimental.display().to_string();
        let with = |k: &str| (k == "PROTONPATH").then(|| exp.clone());
        assert_eq!(find_proton_in(&roots, &with, "").unwrap().name, "Proton - Experimental");
        std::fs::remove_dir_all(&tools).unwrap();
        assert_eq!(find_proton_in(&roots, &env, "").unwrap().name, "Proton - Experimental");
        assert_eq!(find_proton_in(&roots[..1], &env, ""), None);
    }

    #[test]
    fn should_know_a_ge_proton_in_a_folder_of_another_name() {
        let s = Scratch::new("proton-package");
        let (first, second) = (s.0.root.join("usr/share/steam"), s.0.root.join(".local/share/Steam"));
        let package = first.join("compatibilitytools.d/proton-ge-custom");
        put(&package.join("proton"), 0o755);
        std::fs::write(package.join("version"), "1797275376 GE-Proton11-19\n").unwrap();
        let cachyos = first.join("compatibilitytools.d/proton-cachyos");
        put(&cachyos.join("proton"), 0o755);
        std::fs::write(cachyos.join("version"), "1797999999 proton-cachyos-11.0-20261218\n").unwrap();
        put(&second.join("compatibilitytools.d/GE-Proton11-19/proton"), 0o755);
        let env = |_: &str| None;
        let roots = [first.clone(), second.clone()];
        assert_eq!(find_proton_in(&roots, &env, ""), Some(ProtonPick { path: package.clone(), name: "GE-Proton11-19".into(), old: false }), "the earlier root of one version");
        let roots = [second.clone(), first.clone()];
        assert_eq!(find_proton_in(&roots, &env, "").unwrap().path, second.join("compatibilitytools.d/GE-Proton11-19"));
        put(&second.join("compatibilitytools.d/GE-Proton11-20/proton"), 0o755);
        assert_eq!(find_proton_in(&[first, second], &env, "").unwrap().name, "GE-Proton11-20");
        assert_eq!(find_proton_in(&[], &env, &package.display().to_string()).unwrap().name, "GE-Proton11-19", "a chosen one is named the same way");
    }

    #[test]
    fn should_find_proton_experimental_in_another_steam_library() {
        let s = Scratch::new("proton-library");
        let (steam, library) = (s.0.root.join(".local/share/Steam"), s.0.root.join("games/SteamLibrary"));
        put(&steam.join("compatibilitytools.d/GE-Proton10-30/proton"), 0o755);
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        let vdf = format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", steam.display(), library.display());
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        let (roots, env) = ([steam], |_: &str| None);
        assert!(find_proton_in(&roots, &env, "").unwrap().old, "only an old GE-Proton yet");
        let experimental = library.join("steamapps/common/Proton - Experimental");
        put(&experimental.join("proton"), 0o755);
        assert_eq!(find_proton_in(&roots, &env, ""), Some(ProtonPick { path: experimental, name: "Proton - Experimental".into(), old: false }));
    }

    #[test]
    fn should_show_the_proton_in_use_and_keep_the_players_choice() {
        let s = Scratch::new("proton-row");
        let steam = s.0.root.join(".local/share/Steam");
        let ge = steam.join("compatibilitytools.d/GE-Proton11-19");
        put(&ge.join("proton"), 0o755);
        let chosen = s.0.root.join("own/Proton - Experimental");
        put(&chosen.join("proton"), 0o755);
        let (roots, env) = ([steam], |_: &str| None);
        let automatic = ProtonView { found: true, name: "GE-Proton11-19".into(), path: ge.display().to_string(), chosen: false, old: false };
        assert_eq!(proton_set_in(&s.0, "", &roots, &env), Ok(automatic.clone()));
        let path = chosen.display().to_string();
        let mine = ProtonView { found: true, name: "Proton - Experimental".into(), path: path.clone(), chosen: true, old: false };
        assert_eq!(proton_set_in(&s.0, &path, &roots, &env), Ok(mine));
        assert_eq!(Config::load(&s.0).linux_proton, path);
        for bad in [s.0.root.display().to_string(), "own/Proton - Experimental".into(), "/no/such/proton".into()] {
            assert_eq!(proton_set_in(&s.0, &bad, &roots, &env), Err("not_proton".to_string()), "{bad}");
        }
        assert_eq!(Config::load(&s.0).linux_proton, path, "a refused folder changes nothing");
        std::fs::remove_dir_all(&chosen).unwrap();
        let gone = ProtonView { found: false, name: String::new(), path: path.clone(), chosen: true, old: false };
        assert_eq!(proton_view(&path, find_proton_in(&roots, &env, &path)), gone);
        assert_eq!(proton_set_in(&s.0, "", &roots, &env), Ok(automatic));
        assert_eq!(Config::load(&s.0).linux_proton, "");
    }

    #[test]
    fn should_name_the_fields_of_the_proton_row_as_the_window_reads_them() {
        let view = ProtonView { found: true, name: "GE-Proton11-19".into(), path: "/home/a/x".into(), chosen: false, old: true };
        assert_eq!(serde_json::to_value(view).unwrap(), serde_json::json!({ "found": true, "name": "GE-Proton11-19", "path": "/home/a/x", "chosen": false, "old": true }));
    }

    const PROTON_LOG: &[u8] = b"INFO: umu-launcher version 1.2.9\n\x1b[2m2026-12-19T02:45:56.765165Z\x1b[0m \x1b[32m INFO\x1b[0m bogdy: start\nProtonFixes[12345] INFO: Running protonfix\n2026-12-19T02:45:56.765183Z ERROR bogdy_gpu::host: device removed\n  the seconds before:\n  -15 s: 41.2 fps\n  -1 s: 0.0 fps\n0128:err:module:import_dll Library \xff\xfe.dll not found\n  1 0x000000014000abcd in victory-suspect\nthread 'main' panicked at src/main.rs:1:2";

    #[test]
    fn should_keep_only_what_umu_proton_and_wine_said_in_the_proton_log() {
        let s = Scratch::new("proton-log");
        let log = s.0.root.join("x-runtime.log.proton.log");
        std::fs::write(&log, PROTON_LOG).unwrap();
        drop_engine_lines(&log);
        let want = b"INFO: umu-launcher version 1.2.9\nProtonFixes[12345] INFO: Running protonfix\n0128:err:module:import_dll Library \xff\xfe.dll not found\n  1 0x000000014000abcd in victory-suspect\nthread 'main' panicked at src/main.rs:1:2";
        assert_eq!(std::fs::read(&log).unwrap(), want);
        assert_eq!(std::fs::read_dir(&s.0.root).unwrap().count(), 1, "no temporary file left");
    }

    #[test]
    fn should_leave_the_proton_log_as_it_was_when_it_cannot_be_rewritten() {
        let s = Scratch::new("proton-log-kept");
        let log = s.0.root.join("x-runtime.log.proton.log");
        std::fs::write(&log, PROTON_LOG).unwrap();
        std::fs::create_dir_all(rewritten(&log)).unwrap();
        drop_engine_lines(&log);
        assert_eq!(std::fs::read(&log).unwrap(), PROTON_LOG);
        let none = s.0.root.join("y-runtime.log.proton.log");
        drop_engine_lines(&none);
        assert!(!none.exists() && !rewritten(&none).exists());
    }

    #[test]
    fn should_look_in_steam_when_protonpath_names_no_folder() {
        let s = Scratch::new("proton-keyword");
        let steam = s.0.root.join(".local/share/Steam");
        put(&steam.join("compatibilitytools.d/GE-Proton11-19-x86_64/proton"), 0o755);
        let roots = [steam];
        let keyword = |k: &str| (k == "PROTONPATH").then(|| "GE-Proton".to_string());
        assert_eq!(find_proton_in(&roots, &keyword, "").unwrap().name, "GE-Proton11-19-x86_64");
    }

    #[test]
    fn should_give_the_window_and_play_the_same_prepare_key() {
        let s = Scratch::new("proton-key");
        let tool = s.0.root.join("GE-Proton11-19-x86_64");
        put(&tool.join("proton"), 0o755);
        std::fs::write(tool.join("version"), "1797275376 GE-Proton11-19\n").unwrap();
        let pick = ProtonPick { path: tool.clone(), name: "GE-Proton11-19-x86_64".into(), old: false };
        let start = Start { root: s.0.root.join("versions/v1.0.0"), exe_sha256: "ab".into(), console: "series-x", ..Default::default() };
        let env = |_: &str| None;
        let nvidia = Some("NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.95.05  Release Build\n");
        let prefix = s.0.root.join("proton");
        let wine = WineStart { prefix: &prefix, proton: &tool, install: &start.root, card: None, folders: &[] };
        for fault in [false, true] {
            let mut window = start.clone();
            identify_with(&mut window, &pick, None, fault, &env, nvidia);
            let mut play = start.clone();
            identify_with(&mut play, &pick, None, fault, &env, nvidia);
            play.env.extend(platform::wine_env(&wine, &env));
            assert_eq!(crate::engine::prepare_key(&window), crate::engine::prepare_key(&play), "fault report {fault}");
            assert_ne!(crate::engine::prepare_key(&window), crate::engine::prepare_key(&start));
            assert_eq!(window.runtime, "1797275376 GE-Proton11-19");
            assert_eq!(window.driver, "580.95.05");
        }
        let mut no_nvidia = start.clone();
        identify_with(&mut no_nvidia, &pick, None, false, &env, None);
        assert_eq!(no_nvidia.driver, "");
    }

    #[test]
    fn should_add_the_fault_report_to_the_start_and_to_its_prepare_key() {
        use crate::engine::prepare_key;
        let s = Scratch::new("proton-fault");
        let tool = s.0.root.join("GE-Proton11-19-x86_64");
        put(&tool.join("proton"), 0o755);
        let pick = ProtonPick { path: tool, name: "GE-Proton11-19-x86_64".into(), old: false };
        let start = Start { root: s.0.root.join("versions/v1.0.0"), exe_sha256: "ab".into(), console: "series-x", ..Default::default() };
        let made = |fault: bool, env: Lookup| {
            let mut start = start.clone();
            identify_with(&mut start, &pick, None, fault, env, None);
            start
        };
        let none = |_: &str| None;
        let off = made(false, &none);
        assert!(!off.env.keys().chain(off.settings.keys()).any(|k| k.starts_with("VKD3D_")));
        assert_eq!(prepare_key(&off), prepare_key(&Start { runtime: off.runtime.clone(), ..start.clone() }), "the key of a player with neither stays as it was");
        let on = made(true, &none);
        assert_eq!((on.env["VKD3D_CONFIG"].as_str(), on.env["VKD3D_DEBUG"].as_str()), ("fault", "err"));
        assert_eq!(on.settings.get("VKD3D_CONFIG").map(String::as_str), Some("fault"), "the session keeps it");
        assert!(!on.settings.contains_key("VKD3D_DEBUG"));
        assert_ne!(prepare_key(&on), prepare_key(&off));
        let level = |k: &str| (k == "VKD3D_DEBUG").then(|| "warn".to_string());
        let louder = made(true, &level);
        assert_eq!(louder.env["VKD3D_DEBUG"], "warn");
        assert_eq!(prepare_key(&louder), prepare_key(&on), "the log level makes no other pipelines");
        let own = |k: &str| (k == "VKD3D_CONFIG").then(|| "dxr".to_string());
        let theirs = made(false, &own);
        assert_eq!(theirs.settings["VKD3D_CONFIG"], "dxr");
        assert!(!theirs.env.contains_key("VKD3D_DEBUG"), "left to the environment with the setting off");
        assert_ne!(prepare_key(&theirs), prepare_key(&off), "the environment's own options are part of the key");
        assert_eq!(made(true, &own).env["VKD3D_CONFIG"], "dxr,fault");
    }

    #[test]
    fn should_set_the_descriptor_heap_where_this_proton_turns_it_off_on_nvidias_driver() {
        let s = Scratch::new("proton-heap");
        let tool = |name: &str, library: &[u8]| {
            let tool = s.0.root.join(name);
            put(&tool.join("proton"), 0o755);
            put(&tool.join(VKD3D_LIBRARY), 0o644);
            std::fs::write(tool.join(VKD3D_LIBRARY), library).unwrap();
            ProtonPick { path: tool, name: name.into(), old: false }
        };
        let ge = tool("GE-Proton11-19-x86_64", b"MZ\0Disabling VK_EXT_descriptor_heap on NVIDIA, set PROTON_VKD3D_DESCRIPTOR_HEAP=1 to keep it.\n\0");
        let other = tool("proton-cachyos", b"MZ\0VK_EXT_descriptor_heap enabled (%zu / %zu size, raw uav counter %s).\n\0");
        let none = ProtonPick { path: s.0.root.join("Proton 9.0"), name: "Proton 9.0".into(), old: true };
        let start = Start { root: s.0.root.join("versions/v1.0.0"), exe_sha256: "ab".into(), console: "series-x", ..Default::default() };
        let env = |_: &str| None;
        let nvidia = Some("NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  620.85.02  Release Build\n");
        let made = |pick: &ProtonPick, heap: Option<bool>, nvidia: Option<&str>| {
            let mut start = start.clone();
            identify_with(&mut start, pick, heap, false, &env, nvidia);
            start
        };
        let set = |start: &Start| start.env.get("PROTON_VKD3D_DESCRIPTOR_HEAP").cloned();
        let own = made(&ge, None, nvidia);
        assert_eq!(set(&own).as_deref(), Some("1"));
        assert_eq!(own.settings["PROTON_VKD3D_DESCRIPTOR_HEAP"], "1", "the session keeps it");
        assert_eq!(set(&made(&ge, None, None)), None, "only NVIDIA's driver loses the extension");
        assert_eq!(set(&made(&other, None, nvidia)), None, "this Proton keeps the extension");
        assert_eq!(set(&made(&none, None, nvidia)), None, "no vkd3d-proton library there");
        let off = made(&ge, Some(false), nvidia);
        assert!(set(&off).is_none() && !off.settings.contains_key("PROTON_VKD3D_DESCRIPTOR_HEAP"), "the player turned it off");
        assert_eq!(set(&made(&other, Some(true), None)).as_deref(), Some("1"), "the player turned it on");
        assert_ne!(crate::engine::prepare_key(&own), crate::engine::prepare_key(&off));
        assert!(turns_heap_off(&ge.path, true) && !turns_heap_off(&ge.path, false) && !turns_heap_off(&other.path, true) && !turns_heap_off(&none.path, true));
    }

    #[test]
    fn should_take_only_microsofts_compiler() {
        let s = Scratch::new("compiler");
        assert!(!have_compiler(&s.0));
        std::fs::create_dir_all(compiler_file(&s.0).parent().unwrap()).unwrap();
        std::fs::write(compiler_file(&s.0), "not the dll").unwrap();
        assert!(!have_compiler(&s.0));
    }

    #[test]
    fn should_install_nothing_from_a_cabinet_that_is_not_microsofts() {
        let s = Scratch::new("cab");
        let cab = s.0.root.join("x.cab");
        std::fs::write(&cab, b"MSCF not a cabinet").unwrap();
        let dll = compiler_file(&s.0);
        std::fs::create_dir_all(dll.parent().unwrap()).unwrap();
        assert_eq!(unpack_compiler(&cab, &dll), Err("compiler_failed".to_string()));
        assert!(!dll.exists());
        assert_eq!(std::fs::read_dir(dll.parent().unwrap()).unwrap().count(), 0, "no temporary folder left");
    }

    #[test]
    fn should_put_the_compiler_beside_the_engine_without_rewriting_it() {
        use std::os::unix::fs::MetadataExt;
        let s = Scratch::new("place");
        let (dll, root) = (s.0.root.join("d3dcompiler_47.dll"), s.0.root.join("v1"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&dll, "dll bytes").unwrap();
        place_compiler(&dll, &root).unwrap();
        let placed = root.join(COMPILER_DLL);
        assert_eq!(std::fs::read(&placed).unwrap(), b"dll bytes");
        let inode = std::fs::metadata(&placed).unwrap().ino();
        place_compiler(&dll, &root).unwrap();
        assert_eq!(std::fs::metadata(&placed).unwrap().ino(), inode, "a running engine may have it mapped");
    }

    #[test]
    fn should_name_the_real_folder_behind_a_link() {
        let s = Scratch::new("links");
        let (real, link) = (s.0.root.join("drive").join("games"), s.0.root.join("games"));
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let got = with_real_folders(&[&link, Path::new("/no/such/folder")]);
        assert_eq!(got, [link.clone(), PathBuf::from("/no/such/folder"), real.canonicalize().unwrap()]);
    }

    #[test]
    #[ignore]
    fn fetches_the_compiler_from_microsoft() {
        let s = Scratch::new("fetch");
        let dll = ensure_compiler(&s.0, &|_| ()).unwrap();
        assert!(dll == compiler_file(&s.0) && have_compiler(&s.0));
        assert_eq!(std::fs::read_dir(s.0.downloads()).unwrap().count(), 0, "the cabinet is deleted");
    }

    const STAND_IN: &str = "VICTORY_SUSPECT_TEST_STAND_IN";

    /// umu-run's stand-in for the test below (a no-op otherwise): it starts the engine's stand-in in
    /// a process group of its own, as pressure-vessel starts the Wine engine, and waits for it.
    #[test]
    fn stand_in_for_umu_run() {
        use std::os::unix::process::CommandExt;
        let Some(dir) = std::env::var_os(STAND_IN) else { return };
        let mut engine = Command::new("sh").arg0(r"Z:\v\victory-suspect.exe").arg("prepare").current_dir(dir).process_group(0).spawn().unwrap();
        let _ = engine.wait();
    }

    #[test]
    fn should_end_the_engine_a_cancelled_preparation_left_in_its_own_session() {
        let s = Scratch::new("stop");
        std::fs::write(s.0.root.join("prepare"), "trap 'kill $! 2>/dev/null; exit 0' TERM\nsleep 20 &\nwait\n").unwrap();
        let mut umu = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "linux::tests::stand_in_for_umu_run", "--test-threads=1"])
            .env(STAND_IN, &s.0.root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut engine = None;
        for _ in 0..50 {
            engine = engines_below(umu.id()).first().copied();
            if engine.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let engine = engine.expect("the stand-in looks like the engine under Wine");
        assert!(engines_below(std::process::id()).contains(&engine), "found below this test too");
        stop_prepare(&mut umu);
        assert!(umu.try_wait().unwrap().is_some());
        assert!(!scan().iter().any(|p| p.pid == engine), "the engine is gone");
    }

    /// Needs a systemd user session: the engine's stand-in starts in a scope of its own and Cancel still ends it.
    #[test]
    #[ignore]
    fn ends_the_engine_a_cancelled_preparation_left_in_its_scope() {
        let s = Scratch::new("stop-scope");
        std::fs::write(s.0.root.join("prepare"), "trap 'kill $! 2>/dev/null; exit 0' TERM\nsleep 20 &\nwait\n").unwrap();
        let unit = scope().expect("a systemd user session that starts scopes");
        let mut umu = Command::new("systemd-run")
            .args(platform::scope_args(&unit))
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "linux::tests::stand_in_for_umu_run", "--test-threads=1"])
            .env(STAND_IN, &s.0.root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut engine = None;
        for _ in 0..50 {
            engine = engines_below(umu.id()).first().copied();
            if engine.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let engine = engine.expect("the stand-in below the scoped umu-run");
        let cgroup = std::fs::read_to_string(format!("/proc/{engine}/cgroup")).unwrap();
        assert!(cgroup.trim_end().ends_with(&format!("/{unit}.scope")), "{cgroup}");
        stop_prepare(&mut umu);
        assert!(umu.try_wait().unwrap().is_some());
        assert!(!scan().iter().any(|p| p.pid == engine), "the engine is gone");
    }

    #[test]
    #[ignore]
    fn shows_the_games_running_now() {
        println!("running: {:?}", crate::engine::running_game());
    }

    #[test]
    #[ignore]
    fn shows_the_kernels_xid_lines_of_the_last_two_days() {
        let now = crate::home::now();
        println!("{:#?}", xid_lines(now - 2 * 86_400, now));
    }
}
