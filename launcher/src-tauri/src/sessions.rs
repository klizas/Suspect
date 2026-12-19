// SPDX-License-Identifier: GPL-3.0-or-later
//! The history of sessions: what each was played with, its numbers (from its own log and frame
//! times file) and how it ended. On this PC only.

use crate::frametimes::Stats;
use crate::home::{self, Home};
use crate::logscan::Summary;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime};

pub const MOST: usize = 300;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Session {
    /// Seconds since 1970 of its end, and its key.
    pub id: u64,
    pub engine: String,
    pub exe_sha256: String,
    pub gpu: String,
    pub driver: String,
    /// "" or the benchmark run it was (`bench.rs`).
    pub label: String,
    /// The log's file name.
    pub log: String,
    pub outcome: String,
    pub exit_code: u32,
    pub settings: BTreeMap<String, String>,
    pub summary: Summary,
    /// From the frame times file; `None`: not measured.
    pub stats: Option<Stats>,
}

fn file(home: &Home) -> std::path::PathBuf {
    home.launcher().join("sessions.json")
}

/// Oldest first. An unreadable file is set aside, never overwritten.
pub fn load(home: &Home) -> Vec<Session> {
    let path = file(home);
    let Ok(bytes) = std::fs::read(&path) else { return Vec::new() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(&path, path.with_extension(format!("broken-{}.json", home::now())));
        Vec::new()
    })
}

pub fn add(home: &Home, mut s: Session) -> Result<Session, String> {
    let mut all = load(home);
    while all.iter().any(|o| o.id == s.id) {
        s.id += 1;
    }
    all.push(s.clone());
    if all.len() > MOST {
        all.drain(..all.len() - MOST);
    }
    save(home, &all)?;
    Ok(s)
}

pub fn save(home: &Home, all: &[Session]) -> Result<(), String> {
    home::write_atomic(&file(home), serde_json::to_string(all).map_err(|e| e.to_string())?.as_bytes())
}

/// Forgets sessions (an empty list: all of them). Their logs go at a later start ([`prune_logs`]).
pub fn forget(home: &Home, ids: &[u64]) -> Result<(), String> {
    let mut all = load(home);
    all.retain(|s| !ids.is_empty() && !ids.contains(&s.id));
    save(home, &all)
}

/// Logs changed within this stay: another launcher window may be starting the engine with them.
const QUIET: Duration = Duration::from_secs(3600);

/// The logs the kept sessions name; `None` when the file is there but cannot be read.
fn named_logs(home: &Home) -> Option<BTreeSet<String>> {
    match std::fs::read(file(home)) {
        Ok(bytes) => serde_json::from_slice::<Vec<Session>>(&bytes).ok().map(|all| all.into_iter().map(|s| s.log).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(BTreeSet::new()),
        Err(_) => None,
    }
}

/// The files of `logs` that may go: the launcher's own logs and the files beside them, when no kept
/// session names the log, a report would not take it and nothing of it changed for [`QUIET`].
fn unused(files: &[(String, SystemTime)], named: &BTreeSet<String>, now: SystemTime) -> Vec<String> {
    let mut logs: BTreeMap<&str, (Option<SystemTime>, SystemTime, Vec<&str>)> = BTreeMap::new();
    for (name, at) in files {
        let Some(log) = crate::engine::log_of(name) else { continue };
        let (own, last, names) = logs.entry(log).or_insert((None, *at, Vec::new()));
        if name == log {
            *own = Some(*at);
        }
        *last = (*last).max(*at);
        names.push(name);
    }
    let mut newest: Vec<(SystemTime, &str)> = logs.iter().filter_map(|(log, (own, _, _))| Some(((*own)?, *log))).collect();
    newest.sort_by(|a, b| b.cmp(a));
    let reported: BTreeSet<&str> = [("-runtime.log", crate::report::RUNS), ("-prepare.log", crate::report::PREPARATIONS)]
        .into_iter()
        .flat_map(|(end, most)| newest.iter().filter(move |(_, log)| log.ends_with(end)).take(most).map(|(_, log)| *log))
        .collect();
    logs.into_iter()
        .filter(|(log, (_, last, _))| !named.contains(*log) && !reported.contains(log) && now.duration_since(*last).is_ok_and(|d| d >= QUIET))
        .flat_map(|(_, (_, _, names))| names.into_iter().map(str::to_string))
        .collect()
}

/// Before a start: removes the logs [`unused`] names. A file that cannot go stays, and nothing goes
/// while the sessions cannot be read.
pub fn prune_logs(home: &Home) {
    let Some(named) = named_logs(home) else { return };
    let (dir, now) = (home.logs(), SystemTime::now());
    let files: Vec<(String, SystemTime)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().and_then(|m| m.modified()).unwrap_or(now))))
        .collect();
    for name in unused(&files, &named, now) {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// Reads a finished run into a session and keeps it.
pub fn record(home: &Home, start: &crate::engine::Start, ended: &crate::engine::Ended, pc: &crate::gpu::Pc, label: &str) -> Result<Session, String> {
    let summary = crate::logscan::scan_file(&ended.log).unwrap_or_default();
    let stats = ended.frames.as_ref().and_then(|f| crate::frametimes::of_file(f, 0.0, 0.0));
    let card = pc.card.clone().unwrap_or_default();
    let mut settings = start.settings.clone();
    if ended.dred {
        // It slows the run down: a difference worth naming in a comparison.
        settings.insert("dred".into(), "1".into());
    }
    add(
        home,
        Session {
            id: home::now(),
            engine: start.tag.clone(),
            exe_sha256: start.exe_sha256.clone(),
            gpu: card.name,
            driver: card.driver,
            label: label.into(),
            log: ended.log.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            outcome: crate::engine::outcome(ended.code, summary.device_lost).into(),
            exit_code: ended.code,
            settings,
            summary,
            stats,
        },
    )
}

/// One line of a comparison: the two values and the change in percent when both are there.
#[derive(Serialize, Debug, PartialEq)]
pub struct Line {
    pub key: &'static str,
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub change_pct: Option<f64>,
    /// Whether a higher value is the better one; `None`: neither.
    pub higher_is_better: Option<bool>,
}

#[derive(Serialize, Debug)]
pub struct Comparison {
    pub lines: Vec<Line>,
    /// Settings that are not the same in both: the numbers then compare more than one thing.
    pub different: Vec<(String, String, String)>,
    pub same_engine: bool,
    pub same_driver: bool,
}

/// B against A.
pub fn compare(a: &Session, b: &Session) -> Comparison {
    let stat = |f: fn(&Stats) -> f64| (a.stats.as_ref().map(f), b.stats.as_ref().map(f));
    let (fps_a, fps_b) = match stat(|s| s.avg_fps) {
        (Some(x), Some(y)) => (Some(x), Some(y)),
        // Without both frame files: the logs' medians, never one of each.
        _ => (a.summary.real_fps, b.summary.real_fps),
    };
    let mb = |v: u64| (v > 0).then_some(v as f64);
    let rows = [
        ("real_fps", (fps_a, fps_b), Some(true)),
        ("presented_fps", (a.summary.presented_fps, b.summary.presented_fps), Some(true)),
        ("low1", stat(|s| s.low1_fps), Some(true)),
        ("low01", (a.stats.as_ref().and_then(|s| s.low01_fps), b.stats.as_ref().and_then(|s| s.low01_fps)), Some(true)),
        ("mean_ms", stat(|s| s.mean_ms), Some(false)),
        ("p95_ms", stat(|s| s.p95_ms), Some(false)),
        ("p99_ms", stat(|s| s.p99_ms), Some(false)),
        ("prep_ms", (a.summary.prep_ms, b.summary.prep_ms), Some(false)),
        ("gpu_ms", (a.summary.gpu_ms, b.summary.gpu_ms), Some(false)),
        ("gpu_wait_ms", (a.summary.gpu_wait_ms, b.summary.gpu_wait_ms), None),
        ("draws", (a.summary.draws, b.summary.draws), None),
        ("vram", (mb(a.summary.vram_peak_mb), mb(b.summary.vram_peak_mb)), None),
        ("shared", (mb(a.summary.shared_peak_mb), mb(b.summary.shared_peak_mb)), Some(false)),
        ("over_50", stat(|s| s.over_50 as f64 / (s.seconds / 60.0).max(0.1)), Some(false)),
    ];
    let lines = rows
        .into_iter()
        .filter(|(_, (x, y), _)| x.is_some() || y.is_some())
        .map(|(key, (x, y), higher_is_better)| {
            let change_pct = x.zip(y).filter(|(x, _)| *x > 0.0).map(|(x, y)| ((y - x) / x * 1000.0).round() / 10.0);
            Line { key, a: x, b: y, change_pct, higher_is_better }
        })
        .collect();
    let keys: std::collections::BTreeSet<&String> = a.settings.keys().chain(b.settings.keys()).collect();
    let of = |s: &Session, k: &String| s.settings.get(k).cloned().unwrap_or_default();
    let different = keys.into_iter().filter(|k| of(a, k) != of(b, k)).map(|k| (k.clone(), of(a, k), of(b, k))).collect();
    Comparison { lines, different, same_engine: a.exe_sha256 == b.exe_sha256 && a.engine == b.engine, same_driver: a.driver == b.driver }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn session(id: u64, fps: f64) -> Session {
        let stats = Stats { avg_fps: fps, low1_fps: fps / 2.0, seconds: 60.0, ..Stats::default() };
        Session { id, engine: "v1".into(), stats: Some(stats), settings: [("upscaler".to_string(), "dlss".to_string())].into(), ..Session::default() }
    }

    #[test]
    fn should_keep_the_newest_sessions_each_with_its_own_key() {
        let s = Scratch::new("sessions");
        for _ in 0..3 {
            add(&s.0, session(7, 30.0)).unwrap();
        }
        assert_eq!(load(&s.0).iter().map(|s| s.id).collect::<Vec<_>>(), [7, 8, 9]);
        forget(&s.0, &[8]).unwrap();
        assert_eq!(load(&s.0).len(), 2);
        forget(&s.0, &[]).unwrap();
        assert!(load(&s.0).is_empty());
        std::fs::write(file(&s.0), "[{").unwrap();
        assert!(load(&s.0).is_empty() && !file(&s.0).exists(), "set aside");
    }

    #[test]
    fn should_compare_two_sessions_and_name_what_else_differs() {
        let (a, mut b) = (session(1, 20.0), session(2, 25.0));
        b.settings.insert("upscaler".into(), "off".into());
        b.driver = "621.47".into();
        let c = compare(&a, &b);
        assert_eq!(c.lines[0], Line { key: "real_fps", a: Some(20.0), b: Some(25.0), change_pct: Some(25.0), higher_is_better: Some(true) });
        assert_eq!(c.different, [("upscaler".to_string(), "dlss".to_string(), "off".to_string())]);
        assert!(c.same_engine && !c.same_driver);
        assert!(!c.lines.iter().any(|l| l.key == "gpu_ms"), "not measured: not listed");
    }

    const BESIDE: [&str; 5] = [".stdout.log", ".proton.log", ".launch.json", ".exit.json", ".frames.txt"];

    fn run(n: u32) -> String {
        format!("20261201-120000-000-{n:08x}-runtime.log")
    }

    fn preparation(n: u32) -> String {
        format!("20261201-120000-000-{n:08x}-prepare.log")
    }

    fn with_files(log: &str, ends: &[&str], at: SystemTime) -> Vec<(String, SystemTime)> {
        ends.iter().map(|end| (format!("{log}{end}"), at)).collect()
    }

    #[test]
    fn should_let_go_only_of_the_logs_no_session_report_or_start_needs() {
        let now = SystemTime::now();
        let days = |d: u64| now - Duration::from_secs(d * 86_400);
        let minutes = |m: u64| now - Duration::from_secs(m * 60);
        let whole = [&[""][..], &BESIDE[..]].concat();
        let mut files = Vec::new();
        for (n, d) in [(1, 10), (2, 9), (4, 3), (5, 2), (6, 1)] {
            files.extend(with_files(&run(n), &whole, days(d)));
        }
        files.extend(with_files(&run(3), &[""], days(8)));
        files.extend(with_files(&run(7), &[".frames.txt"], days(7)));
        files.extend(with_files(&run(8), &[".frames.txt"], days(7)));
        files.extend(with_files(&run(9), &[".launch.json"], minutes(1)));
        files.extend(with_files(&run(10), &[""], days(6)));
        files.extend(with_files(&run(10), &[".proton.log"], minutes(10)));
        files.extend(with_files(&preparation(1), &["", ".stdout.log", ".proton.log"], days(5)));
        files.extend(with_files(&preparation(2), &["", ".stdout.log", ".proton.log"], days(4)));
        let others = ["gpu-hang-dred-next.txt", "crash.dmp", "x-runtime.log", "20261213-170000-runtime.log", "20261201-120000-000-0000000A-runtime.log"];
        files.extend(others.iter().map(|n| (n.to_string(), days(30))));
        files.extend(with_files(&run(2), &[".launch.4242-0.part", ".bak"], days(30)));
        let named: BTreeSet<String> = [run(1), run(8)].into();
        let mut gone = unused(&files, &named, now);
        gone.sort();
        let mut want: Vec<String> = whole.iter().map(|end| format!("{}{end}", run(2))).collect();
        want.extend([run(3), format!("{}.frames.txt", run(7))]);
        want.extend(["", ".stdout.log", ".proton.log"].map(|end| format!("{}{end}", preparation(1))));
        want.sort();
        assert_eq!(gone, want, "the session's run, the newest three runs and preparation, and what changed in the last hour stay");
        assert!(unused(&files, &BTreeSet::new(), now).contains(&run(1)), "forgotten: its logs may go");
    }

    fn put(home: &Home, name: &str, days_old: u64) {
        let path = home.logs().join(name);
        std::fs::write(&path, name).unwrap();
        let at = SystemTime::now() - Duration::from_secs(days_old * 86_400);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
    }

    fn left(home: &Home) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(home.logs()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn should_prune_the_logs_folder_and_nothing_while_the_sessions_cannot_be_read() {
        let s = Scratch::new("prune-logs");
        std::fs::create_dir_all(s.0.logs()).unwrap();
        for (n, d) in [(1, 10), (2, 9), (3, 3), (4, 2), (5, 1)] {
            put(&s.0, &run(n), d);
            put(&s.0, &format!("{}.frames.txt", run(n)), d);
        }
        put(&s.0, "gpu-hang-dred-next.txt", 30);
        std::fs::create_dir_all(s.0.logs().join(format!("{}.exit.json", run(2)))).unwrap();
        let everything = left(&s.0);
        std::fs::create_dir_all(s.0.launcher()).unwrap();
        std::fs::write(file(&s.0), "[{").unwrap();
        prune_logs(&s.0);
        assert_eq!(left(&s.0), everything, "which logs the sessions name is not known");
        assert!(file(&s.0).exists(), "setting the file aside is for load");
        save(&s.0, &[Session { log: run(1), ..Session::default() }]).unwrap();
        prune_logs(&s.0);
        let mut want = everything.clone();
        want.retain(|n| !n.starts_with(&run(2)) || n.ends_with(".exit.json"));
        assert_eq!(left(&s.0), want, "a folder is never a log");
        std::fs::remove_file(file(&s.0)).unwrap();
        prune_logs(&s.0);
        want.retain(|n| !n.starts_with(&run(1)));
        assert_eq!(left(&s.0), want, "no session names it any more");
    }

    #[test]
    fn should_not_mix_a_frame_file_with_a_log_median() {
        let mut b = session(2, 25.0);
        b.stats = None;
        b.summary.real_fps = Some(40.0);
        assert_eq!(compare(&session(1, 20.0), &b).lines.iter().find(|l| l.key == "real_fps").map(|l| (l.a, l.b)), Some((None, Some(40.0))));
    }
}
