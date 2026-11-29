//! Antigravity CLI (`agy`) plan quota.
//!
//! agy has no web page or API for its quota. What it does document is its
//! status-line hook: on every agent state change it runs a command with
//! `cmd /c` and pipes a JSON snapshot to it, including `quota` (per bucket:
//! `remaining_fraction`, `reset_time`), `plan_tier` and `email`.
//! (https://antigravity.google/docs/cli/statusline/)
//!
//! So the hook is Windows' own `more`, redirected to a file in agy's own
//! folder: nothing to install, no impersonation, no token, nothing leaves
//! the machine. It writes to a temp file and only swaps it in when it got
//! data: on `/exit` agy runs the hook once more with nothing to read, and a
//! plain `more > file` blanked the snapshot (seen with agy 1.5.19).
//! `stack_with_default` keeps agy's own status line as it was.
//! The catch: the numbers are as fresh as the last time agy ran.

use super::{Usage, Window};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

/// Lives in agy's own folder, not ours: if this app is uninstalled with its
/// data, the hook still has somewhere to write and agy shows no errors.
const SNAPSHOT: &str = "llm-usage-overlay-statusline.json";

fn agy_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE").ok_or("no USERPROFILE")?;
    Ok(Path::new(&home).join(".gemini").join("antigravity-cli"))
}

fn snapshot_path(_app: &AppHandle) -> Result<PathBuf, String> {
    Ok(agy_dir()?.join(SNAPSHOT))
}

fn tmp_path(snapshot: &Path) -> PathBuf {
    let mut t = snapshot.as_os_str().to_owned();
    t.push(".tmp");
    PathBuf::from(t)
}

fn agy_settings() -> Result<PathBuf, String> {
    Ok(agy_dir()?.join("settings.json"))
}

/// agy passes the command to `cmd /c` with any quotes escaped, so quoting a
/// path does not work: the path must not need quoting.
fn hook_command(snapshot: &Path) -> Result<String, String> {
    let p = snapshot.to_string_lossy();
    if p.chars().any(|c| c.is_whitespace() || "&|<>^%\"()".contains(c)) {
        return Err(format!("unsupported path for the Antigravity hook: {p}"));
    }
    let t = tmp_path(snapshot);
    let t = t.to_string_lossy();
    Ok(format!("more > {t} && findstr . {t} >nul && move /y {t} {p} >nul"))
}

/// The hook v0.1.5–v0.1.6 registered; swapped for `hook_command` on sight.
fn legacy_hook_command(snapshot: &Path) -> String {
    format!("more > {}", snapshot.to_string_lossy())
}

/// Replace an old hook of ours with the current one. Anything else is left alone.
fn upgrade_hook(snapshot: &Path) {
    let (Ok(settings), Ok(cmd)) = (agy_settings(), hook_command(snapshot)) else { return };
    let Ok(mut m) = read_settings(&settings) else { return };
    let legacy = legacy_hook_command(snapshot);
    if m.get("statusLine").and_then(|s| s["command"].as_str()) != Some(legacy.as_str()) {
        return;
    }
    if let Some(Value::Object(sl)) = m.get_mut("statusLine") {
        sl.insert("command".into(), Value::String(cmd));
    }
    if let Ok(out) = serde_json::to_string_pretty(&Value::Object(m)) {
        let _ = std::fs::write(&settings, out);
    }
}

fn read_settings(path: &Path) -> Result<serde_json::Map<String, Value>, String> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(Default::default()),
        Ok(s) => match serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) {
            Ok(Value::Object(m)) => Ok(m),
            _ => Err("could not read Antigravity's settings.json".into()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// Register the hook in agy's settings.json. Never overwrites a status line
/// the user already has.
pub fn connect(app: &AppHandle) -> Result<(), String> {
    let settings = agy_settings()?;
    if !settings.parent().is_some_and(|d| d.is_dir()) {
        return Err("Antigravity CLI not found: install agy and sign in first".into());
    }
    let cmd = hook_command(&snapshot_path(app)?)?;
    let mut m = read_settings(&settings)?;
    if let Some(cur) = m.get("statusLine") {
        if cur["command"].as_str() == Some(cmd.as_str()) {
            return Ok(());
        }
        let snap = snapshot_path(app)?;
        if cur["command"].as_str() == Some(legacy_hook_command(&snap).as_str()) {
            upgrade_hook(&snap);
            return Ok(());
        }
        return Err("Antigravity already has a custom status line (statusLine in settings.json)".into());
    }
    m.insert(
        "statusLine".into(),
        json!({ "type": "command", "command": cmd, "stack_with_default": true }),
    );
    let out = serde_json::to_string_pretty(&Value::Object(m)).map_err(|e| e.to_string())?;
    std::fs::write(&settings, out).map_err(|e| e.to_string())
}

/// Undo `connect`: remove our hook (only ours) and the snapshot.
pub fn disconnect(app: &AppHandle) {
    let Ok(snap) = snapshot_path(app) else { return };
    if let (Ok(settings), Ok(cmd)) = (agy_settings(), hook_command(&snap)) {
        if let Ok(mut m) = read_settings(&settings) {
            let cur = m.get("statusLine").and_then(|s| s["command"].as_str());
            if cur == Some(cmd.as_str()) || cur == Some(legacy_hook_command(&snap).as_str()) {
                m.remove("statusLine");
                if let Ok(out) = serde_json::to_string_pretty(&Value::Object(m)) {
                    let _ = std::fs::write(&settings, out);
                }
            }
        }
    }
    let _ = std::fs::remove_file(tmp_path(&snap));
    let _ = std::fs::remove_file(snap);
}

pub fn fetch(app: &AppHandle, u: &mut Usage) -> Result<(), String> {
    let path = snapshot_path(app)?;
    upgrade_hook(&path);
    let raw = match std::fs::read_to_string(&path) {
        // Blanked by the old hook on agy's /exit.
        Ok(s) if s.trim().is_empty() => return Err("no Antigravity data yet: open agy once".into()),
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err("no Antigravity data yet: open agy once".into())
        }
        Err(e) => return Err(e.to_string()),
    };
    // agy may be rewriting the file right now; the next refresh will catch it.
    let v: Value = serde_json::from_str(raw.trim().trim_start_matches('\u{feff}'))
        .map_err(|_| "Antigravity data is being written, retrying on next refresh".to_string())?;
    let read_at: Option<DateTime<Utc>> =
        std::fs::metadata(&path).and_then(|m| m.modified()).ok().map(DateTime::<Utc>::from);
    let (windows, others) = parse(&v, Utc::now());
    if windows.is_empty() {
        return Err("no Gemini quota in Antigravity's data (new format?)".into());
    }
    u.windows = windows;
    let mut note: Vec<String> = vec![];
    if let Some(t) = v["plan_tier"].as_str().filter(|s| !s.is_empty()) {
        note.push(t.to_string());
    }
    if !others.is_empty() {
        note.push(format!("Claude/GPT {others}"));
    }
    if let Some(t) = read_at {
        note.push(format!("agy {}", ago(Utc::now() - t)));
    }
    u.note = Some(note.join(" · "));
    if let Some(t) = read_at {
        u.fetched_at = t.to_rfc3339();
    }
    Ok(())
}

fn ago(d: chrono::Duration) -> String {
    let m = d.num_minutes().max(0);
    if m < 1 {
        "just now".into()
    } else if m < 60 {
        format!("{m} min ago")
    } else if m < 48 * 60 {
        format!("{} h ago", m / 60)
    } else {
        format!("{} d ago", m / 1440)
    }
}

/// One bucket → (pct used, reset). A window whose reset time has passed was
/// reset since agy last looked, so it is at 0 %. agy reports a window that has
/// not started as the Unix epoch.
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

    #[test]
    fn parses_real_snapshot() {
        // Shape captured from agy 1.5.18 on 2026-11-27.
        let v: Value = serde_json::from_str(
            r#"{"plan_tier":"Google AI Pro","quota":{
            "3p-5h":{"remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z","reset_in_seconds":0},
            "3p-weekly":{"remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z","reset_in_seconds":0},
            "gemini-5h":{"remaining_fraction":0.8621743,"reset_time":"2026-11-27T17:55:41Z","reset_in_seconds":4161},
            "gemini-weekly":{"remaining_fraction":0.9299697,"reset_time":"2026-12-03T23:54:26Z","reset_in_seconds":544086}}}"#,
        )
        .unwrap();
        let now = DateTime::parse_from_rfc3339("2026-11-27T16:46:00Z").unwrap().with_timezone(&Utc);
        let (ws, others) = parse(&v, now);
        assert_eq!(ws.len(), 2);
        assert_eq!(ws[0].name, "5 h");
        assert!((ws[0].pct - 13.78).abs() < 0.01);
        assert_eq!(ws[1].name, "7 d");
        assert!((ws[1].pct - 7.0).abs() < 0.01);
        assert_eq!(others, "");

        // After the 5 h reset passes, that window is back to 0 %.
        let later = DateTime::parse_from_rfc3339("2026-11-27T18:00:00Z").unwrap().with_timezone(&Utc);
        let (ws, _) = parse(&v, later);
        assert_eq!(ws[0].pct, 0.0);
        assert!(ws[0].resets_at.is_none());
    }

    #[test]
    fn used_third_party_group_goes_to_note() {
        let v = json!({"quota":{
            "gemini-5h":{"remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},
            "3p-5h":{"remaining_fraction":0.75,"reset_time":"2099-01-01T00:00:00Z"}}});
        let (ws, others) = parse(&v, Utc::now());
        assert_eq!(ws[0].pct, 0.0);
        assert_eq!(others, "5 h 25%");
    }

    #[test]
    fn hook_path_rules() {
        assert_eq!(
            hook_command(Path::new(r"C:\Users\a\x.json")).unwrap(),
            r"more > C:\Users\a\x.json.tmp && findstr . C:\Users\a\x.json.tmp >nul && move /y C:\Users\a\x.json.tmp C:\Users\a\x.json >nul"
        );
        assert_eq!(legacy_hook_command(Path::new(r"C:\Users\a\x.json")), r"more > C:\Users\a\x.json");
        assert!(hook_command(Path::new(r"C:\Users\a b\x.json")).is_err());
    }
}
