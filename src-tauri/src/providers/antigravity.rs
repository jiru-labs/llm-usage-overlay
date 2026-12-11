//! Antigravity CLI (`agy`) plan quota.
//!
//! agy has no web page or API for its quota, but since 1.5.26 it has a
//! command for it: `agy usage --json` prints each quota bucket
//! (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) with
//! `remaining_fraction` and `reset_time`. The app runs it hidden on every
//! refresh (see `fetch`): agy signs in as usual and asks Google itself; the
//! app sends nothing anywhere, stores no token and uses no quota.
//!
//! v0.1.5–v0.1.7 read a status-line hook instead; it only updated while agy
//! was running on this PC. That hook and its files are removed on sight.

use super::{Usage, Window};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Normally ~3–4 s, ~40 s seen with slow networks; past this it is stuck.
const RUN_TIMEOUT: Duration = Duration::from_secs(90);

fn agy_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE").ok_or("no USERPROFILE")?;
    Ok(Path::new(&home).join(".gemini").join("antigravity-cli"))
}

fn agy_exe() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(|d| Path::new(&d).join("agy").join("bin").join("agy.exe"))
        .filter(|p| p.is_file());
    local.or_else(|| {
        let paths = std::env::var_os("PATH")?;
        std::env::split_paths(&paths).map(|d| d.join("agy.exe")).find(|p| p.is_file())
    })
}

pub fn connect() -> Result<(), String> {
    agy_exe().ok_or("Antigravity CLI not found: install agy and sign in first")?;
    remove_old_hook();
    Ok(())
}

pub fn disconnect() {
    remove_old_hook();
    if let Ok(dir) = agy_dir() {
        let _ = std::fs::remove_file(dir.join(AGY_LOG));
    }
    *state() = State { good: None, err: None, last_run: None, running: false };
}

/// Take out the status-line hook older versions put in agy's settings.json
/// (only if it is exactly ours), and the files it wrote.
fn remove_old_hook() {
    if let Ok(dir) = agy_dir() {
        remove_old_hook_in(&dir);
    }
}

const SNAPSHOT: &str = "llm-usage-overlay-statusline.json";

fn old_hook_commands(dir: &Path) -> [String; 3] {
    let p = dir.join(SNAPSHOT);
    let p = p.to_string_lossy();
    let t = format!("{p}.tmp");
    [
        format!("more > {p}"),
        format!("more > {t} && findstr . {t} >nul && move /y {t} {p} >nul"),
        format!("more > {t} && findstr quota {t} >nul && move /y {t} {p} >nul"),
    ]
}

fn remove_old_hook_in(dir: &Path) {
    let settings = dir.join("settings.json");
    if let Ok(s) = std::fs::read_to_string(&settings) {
        if let Ok(Value::Object(mut m)) = serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) {
            let cur = m.get("statusLine").and_then(|s| s["command"].as_str()).map(String::from);
            if cur.is_some_and(|c| old_hook_commands(dir).contains(&c)) {
                m.remove("statusLine");
                if let Ok(out) = serde_json::to_string_pretty(&Value::Object(m)) {
                    let _ = std::fs::write(&settings, out);
                }
            }
        }
    }
    for f in [SNAPSHOT, "llm-usage-overlay-statusline.json.tmp"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
}

/// agy's log for our runs, in agy's folder.
const AGY_LOG: &str = "llm-usage-overlay-agy.log";

/// Never run agy more often than this (manual refreshes in a row).
const MIN_GAP: Duration = Duration::from_secs(50);
/// A failed check is only shown once the last good numbers are this old.
const SHOW_ERROR_AFTER_SECS: i64 = 600;

/// What the last runs of `agy usage` gave.
struct State {
    good: Option<(Value, DateTime<Utc>)>,
    err: Option<String>,
    last_run: Option<Instant>,
    running: bool,
}

static STATE: Mutex<State> = Mutex::new(State { good: None, err: None, last_run: None, running: false });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `agy usage` takes ~3–4 s, but up to ~40 s when Google's endpoints are slow
/// to answer (seen 2026-12-08: TLS handshake timeouts). So only the very first
/// check is waited for; after that a refresh shows the last numbers at once,
/// asks agy in the background and sends the result to the window as
/// `antigravity-usage` when it arrives.
pub async fn fetch(app: &AppHandle, u: &mut Usage) -> Result<(), String> {
    let start = {
        let mut s = state();
        if s.running || s.last_run.is_some_and(|t| t.elapsed() < MIN_GAP) {
            None
        } else {
            s.running = true;
            Some(s.good.is_none())
        }
    };
    match start {
        Some(true) => {
            let r = tauri::async_runtime::spawn_blocking(check).await.map_err(|e| e.to_string());
            finish(r.and_then(|r| r));
        }
        Some(false) => {
            let (app, mut later) = (app.clone(), u.clone());
            std::thread::spawn(move || {
                finish(check());
                if let Err(e) = fill(&mut later) {
                    later.error = Some(e);
                }
                let _ = app.emit_to("main", "antigravity-usage", later);
            });
        }
        None => {}
    }
    fill(u)
}

fn finish(r: Result<Value, String>) {
    let mut s = state();
    s.running = false;
    s.last_run = Some(Instant::now());
    match r {
        Ok(v) => {
            s.good = Some((v, Utc::now()));
            s.err = None;
        }
        Err(e) => s.err = Some(e),
    }
}

/// One run of `agy usage --json`, as `{"quota": …}`.
fn check() -> Result<Value, String> {
    let exe = agy_exe().ok_or("Antigravity CLI not found: install agy and sign in first")?;
    let dir = agy_dir()?;
    remove_old_hook_in(&dir);
    // One log file of ours, rewritten each run, instead of a new one in agy's log/ every time.
    let log = dir.join(AGY_LOG);
    let _ = std::fs::remove_file(&log);
    let args = ["--log-file".as_ref(), log.as_os_str(), "usage".as_ref(), "--json".as_ref()];
    let v = usage_to_quota(&run_hidden(&exe, &args, &dir, RUN_TIMEOUT)?)?;
    if parse(&v, Utc::now()).0.is_empty() {
        return Err("no Gemini quota in agy usage (new format?)".into());
    }
    Ok(v)
}

fn fill(u: &mut Usage) -> Result<(), String> {
    let s = state();
    let Some((v, at)) = &s.good else {
        return Err(s.err.clone().unwrap_or_else(|| "checking agy…".into()));
    };
    let (windows, others) = parse(v, Utc::now());
    u.windows = windows;
    u.note = (!others.is_empty()).then(|| format!("Claude/GPT {others}"));
    u.fetched_at = at.to_rfc3339();
    u.error = s.err.clone().filter(|_| (Utc::now() - *at).num_seconds() > SHOW_ERROR_AFTER_SECS);
    Ok(())
}

/// `agy usage --json` → `{"quota": {bucket id: bucket}}`, the shape `parse` reads.
fn usage_to_quota(out: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(out.trim().trim_start_matches('\u{feff}')).map_err(|_| {
        if out.contains("flag provided but not defined") || out.contains("Usage of") {
            "agy is too old for `agy usage`: run agy update".to_string()
        } else {
            "could not read agy usage output".to_string()
        }
    })?;
    if v["status"].as_str() != Some("SUCCESS") {
        let msg = v["response"].as_str().or(v["error"].as_str()).unwrap_or("").trim();
        let msg = msg.lines().next().unwrap_or("").chars().take(160).collect::<String>();
        return Err(if msg.is_empty() { "agy usage failed".into() } else { format!("agy usage: {msg}") });
    }
    let mut quota = serde_json::Map::new();
    for g in v["command"]["data"]["groups"].as_array().into_iter().flatten() {
        for b in g["buckets"].as_array().into_iter().flatten() {
            if let Some(id) = b["id"].as_str() {
                quota.insert(id.to_string(), b.clone());
            }
        }
    }
    Ok(serde_json::json!({ "quota": quota }))
}

/// Run a program with no window and no input; return its stdout. Killed past `timeout`.
fn run_hidden(exe: &Path, args: &[&std::ffi::OsStr], dir: &Path, timeout: Duration) -> Result<String, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // agy's update check spawns a background updater with a console of its own, which
    // Windows Terminal shows as a window flashing open and shut. Our runs skip it; agy
    // still updates itself whenever the user runs it. Only the value "true" works ("1" doesn't).
    cmd.env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start agy: {e}"))?;
    // Read on a thread so a full pipe can never stall the child.
    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    // Sent in chunks: a process agy leaves running (its updater) may hold the
    // pipe open after agy exits, so the end of the pipe can't be waited for.
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("agy timed out".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    };
    // Take what is there; stop at the end of the pipe, after 1 s of quiet or 5 s in all.
    let mut bytes = vec![];
    let until = Instant::now() + Duration::from_secs(5);
    while let Ok(chunk) = rx.recv_timeout(Duration::from_secs(1)) {
        bytes.extend(chunk);
        if Instant::now() > until {
            break;
        }
    }
    let out = String::from_utf8_lossy(&bytes).into_owned();
    // agy reports its own failures as JSON; only an empty answer is an error here.
    if out.trim().is_empty() {
        return Err(format!("agy exited with {status} and no output"));
    }
    Ok(out)
}

/// One bucket → (pct used, reset). A window whose reset time has passed was
/// reset since, so it is at 0 %. agy reports a window that has not started
/// as the Unix epoch.
fn bucket(b: &Value, now: DateTime<Utc>) -> Option<(f64, Option<DateTime<Utc>>)> {
    if b["disabled"].as_bool() == Some(true) {
        return None;
    }
    let left = b["remaining_fraction"].as_f64()?;
    let reset = b["reset_time"]
        .as_str()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
        .filter(|d| d.timestamp() > 0);
    match reset {
        Some(r) if r <= now => Some((0.0, None)),
        r => Some((((1.0 - left) * 100.0).clamp(0.0, 100.0), r)),
    }
}

/// Gemini buckets become the account's windows; the Claude/GPT ("3p") group
/// goes to the note, and only once it has been used.
fn parse(v: &Value, now: DateTime<Utc>) -> (Vec<Window>, String) {
    let q = &v["quota"];
    let mut ws = vec![];
    for (id, name) in [("gemini-5h", "5 h"), ("gemini-weekly", "7 d")] {
        if let Some((pct, r)) = bucket(&q[id], now) {
            ws.push(Window { name: name.into(), pct, resets_at: r.map(|d| d.to_rfc3339()) });
        }
    }
    let mut others = vec![];
    for (id, name) in [("3p-5h", "5 h"), ("3p-weekly", "7 d")] {
        if let Some((pct, Some(_))) = bucket(&q[id], now) {
            others.push(format!("{name} {}%", pct.round()));
        }
    }
    (ws, others.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured from agy 1.5.26 on 2026-12-08 (descriptions shortened).
    const REAL: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t97%\t2026-12-15T08:54:44Z\n","duration_seconds":0,"num_turns":0,"usage":{"input_tokens":0},"command":{"name":"usage","data":{"description":"…","groups":[{"name":"Gemini Models","description":"…","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.9745504260063171,"reset_time":"2026-12-15T08:54:44Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.898201584815979,"reset_time":"2026-12-08T13:54:44Z"}]},{"name":"Claude and GPT models","description":"…","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},{"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;

    #[test]
    fn parses_real_usage() {
        let v = usage_to_quota(REAL).unwrap();
        let now = DateTime::parse_from_rfc3339("2026-12-08T10:45:00Z").unwrap().with_timezone(&Utc);
        let (ws, others) = parse(&v, now);
        assert_eq!(ws.len(), 2);
        assert_eq!(ws[0].name, "5 h");
        assert!((ws[0].pct - 10.18).abs() < 0.01, "{}", ws[0].pct);
        assert_eq!(ws[0].resets_at.as_deref(), Some("2026-12-08T13:54:44+00:00"));
        assert_eq!(ws[1].name, "7 d");
        assert!((ws[1].pct - 2.54).abs() < 0.01, "{}", ws[1].pct);
        // Claude/GPT group unused (epoch reset): not shown.
        assert_eq!(others, "");

        // After the 5 h reset passes, that window is back to 0 %.
        let later = DateTime::parse_from_rfc3339("2026-12-08T14:00:00Z").unwrap().with_timezone(&Utc);
        let (ws, _) = parse(&v, later);
        assert_eq!(ws[0].pct, 0.0);
        assert!(ws[0].resets_at.is_none());
    }

    #[test]
    fn usage_errors() {
        let e = usage_to_quota(r#"{"status":"ERROR","response":"You are not logged into Antigravity.\nmore"}"#).unwrap_err();
        assert_eq!(e, "agy usage: You are not logged into Antigravity.");
        assert_eq!(usage_to_quota(r#"{"status":"ERROR"}"#).unwrap_err(), "agy usage failed");
        assert!(usage_to_quota("Usage of agy.exe:\n  --add-dir").unwrap_err().contains("agy update"));
        assert_eq!(usage_to_quota("garbage").unwrap_err(), "could not read agy usage output");
        // SUCCESS but no buckets: parse finds no windows.
        let v = usage_to_quota(r#"{"status":"SUCCESS","command":{"data":{"groups":[]}}}"#).unwrap();
        assert!(parse(&v, Utc::now()).0.is_empty());
    }

    /// The only test that touches the shared state.
    #[test]
    fn cache_and_errors() {
        let mut u = Usage::default();
        finish(Err("agy timed out".into()));
        assert_eq!(fill(&mut u).unwrap_err(), "agy timed out");

        finish(Ok(usage_to_quota(REAL).unwrap()));
        let mut u = Usage::default();
        fill(&mut u).unwrap();
        assert_eq!(u.windows.len(), 2);
        assert!(u.error.is_none());

        // A failed check right after a good one: keep the numbers, hide the error.
        finish(Err("agy timed out".into()));
        let mut u = Usage::default();
        fill(&mut u).unwrap();
        assert_eq!(u.windows.len(), 2);
        assert!(u.error.is_none());

        // Good numbers 11 min old and still failing: show both.
        if let Some((_, at)) = state().good.as_mut() {
            *at -= chrono::Duration::minutes(11);
        }
        let mut u = Usage::default();
        fill(&mut u).unwrap();
        assert_eq!(u.windows.len(), 2);
        assert_eq!(u.error.as_deref(), Some("agy timed out"));

        disconnect_state_only();
        assert_eq!(fill(&mut Usage::default()).unwrap_err(), "checking agy…");
    }

    fn disconnect_state_only() {
        *state() = State { good: None, err: None, last_run: None, running: false };
    }

    #[test]
    fn used_third_party_group_goes_to_note() {
        let v = serde_json::json!({"quota":{
            "gemini-5h":{"remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},
            "3p-5h":{"remaining_fraction":0.75,"reset_time":"2099-01-01T00:00:00Z"}}});
        let (ws, others) = parse(&v, Utc::now());
        assert_eq!(ws[0].pct, 0.0);
        assert_eq!(others, "5 h 25%");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("llmuo-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn removes_only_our_old_hook() {
        let dir = temp_dir("hook");
        let settings = dir.join("settings.json");
        for cmd in old_hook_commands(&dir) {
            let s = serde_json::json!({"statusLine":{"type":"command","command":cmd,"stack_with_default":true},"trustedWorkspaces":["C:\\x"]});
            std::fs::write(&settings, s.to_string()).unwrap();
            std::fs::write(dir.join(SNAPSHOT), "{}").unwrap();
            remove_old_hook_in(&dir);
            let after: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
            assert!(after.get("statusLine").is_none(), "{cmd}");
            assert_eq!(after["trustedWorkspaces"][0], "C:\\x");
            assert!(!dir.join(SNAPSHOT).exists());
        }
        // Someone else's status line stays.
        let mine = r#"{"statusLine":{"type":"command","command":"my-status.exe"}}"#;
        std::fs::write(&settings, mine).unwrap();
        remove_old_hook_in(&dir);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), mine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_hidden_outcomes() {
        let dir = temp_dir("run");
        let bat = |name: &str, body: &str| {
            let p = dir.join(name);
            std::fs::write(&p, format!("@echo off\r\n{body}\r\n")).unwrap();
            p
        };
        let ok = bat("ok.bat", "echo %*\r\nexit /b 0");
        let silent = bat("silent.bat", "exit /b 3");
        let hang = bat("hang.bat", "ping -n 30 127.0.0.1 >nul");
        let t = Duration::from_secs(20);

        let out = run_hidden(&ok, &["usage".as_ref(), "--json".as_ref()], &dir, t).unwrap();
        assert_eq!(out.trim(), "usage --json");
        assert!(run_hidden(&silent, &[], &dir, t).unwrap_err().contains("no output"));

        // agy's self-update is off for our runs (its updater flashes a console window).
        let env = bat("env.bat", "echo %AGY_CLI_DISABLE_AUTO_UPDATE%");
        assert_eq!(run_hidden(&env, &[], &dir, t).unwrap().trim(), "true");

        // Exits but leaves a child holding the pipe (like agy's updater): output still arrives, fast.
        let orphan = bat("orphan.bat", "echo {\"status\":\"SUCCESS\"}\r\nstart /b cmd /c \"ping -n 20 127.0.0.1 >nul\"\r\nexit /b 0");
        let start = Instant::now();
        let out = run_hidden(&orphan, &[], &dir, t).unwrap();
        assert!(out.starts_with("{\"status\":\"SUCCESS\"}"), "{out}");
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());

        let start = Instant::now();
        let e = run_hidden(&hang, &[], &dir, Duration::from_secs(2)).unwrap_err();
        assert!(e.contains("timed out"), "{e}");
        assert!(start.elapsed() < Duration::from_secs(5));

        assert!(run_hidden(&dir.join("missing.exe"), &[], &dir, t).unwrap_err().contains("could not start"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
