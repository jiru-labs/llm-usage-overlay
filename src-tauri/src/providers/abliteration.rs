//! Abliteration AI usage and prepaid balance.
//!
//! Supports both official credential types automatically:
//! - Organization Admin API key (`billing:read`): GET /v1/organization/balance +
//!   GET /v1/organization/costs (daily USD buckets → today / week / month spend
//!   plus spendable prepaid balance).
//! - Project API key (`ak_...`): GET /v1/credits (prepaid credits total, usage,
//!   and remaining balance).

use super::{check, Periods, Usage};
use chrono::{TimeZone, Utc};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

const BASE: &str = "https://api.abliteration.ai";

#[derive(Clone, Copy, PartialEq, Debug)]
enum KeyMode {
    Admin,
    Project,
}

fn modes() -> &'static Mutex<HashMap<String, KeyMode>> {
    static MODES: OnceLock<Mutex<HashMap<String, KeyMode>>> = OnceLock::new();
    MODES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Clear the cached credential kind when an account is removed.
pub fn forget(id: &str) {
    modes().lock().unwrap().remove(id);
}

fn parse_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

pub async fn fetch(client: &reqwest::Client, id: &str, key: &str, u: &mut Usage) -> Result<(), String> {
    fetch_from(client, BASE, id, key, u).await
}

async fn fetch_from(
    client: &reqwest::Client,
    base: &str,
    id: &str,
    key: &str,
    u: &mut Usage,
) -> Result<(), String> {
    let cached = modes().lock().unwrap().get(id).copied();
    match cached {
        Some(KeyMode::Project) => fetch_credits(client, base, key, u).await,
        Some(KeyMode::Admin) => fetch_admin(client, base, key, u).await,
        None => {
            let resp = client
                .get(format!("{base}/v1/organization/balance"))
                .bearer_auth(key)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            if status.is_success() {
                let bal: Value = resp.json().await.map_err(|e| e.to_string())?;
                modes().lock().unwrap().insert(id.to_string(), KeyMode::Admin);
                apply_balance(&bal, u);
                fetch_costs(client, base, key, u).await
            } else if status.as_u16() == 401 || status.as_u16() == 403 {
                fetch_credits(client, base, key, u).await?;
                modes().lock().unwrap().insert(id.to_string(), KeyMode::Project);
                Ok(())
            } else {
                Err(check(resp).await.unwrap_err())
            }
        }
    }
}

async fn fetch_admin(client: &reqwest::Client, base: &str, key: &str, u: &mut Usage) -> Result<(), String> {
    let resp = client
        .get(format!("{base}/v1/organization/balance"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let bal: Value = check(resp).await?.json().await.map_err(|e| e.to_string())?;
    apply_balance(&bal, u);
    fetch_costs(client, base, key, u).await
}

fn apply_balance(bal: &Value, u: &mut Usage) {
    let avail = parse_num(&bal["available_usd"]);
    u.balance = avail;
    let mut parts = vec![];
    if let Some(b) = avail {
        parts.push(format!("Balance ${b:.2}"));
    }
    match bal["standing_status"].as_str() {
        None | Some("good") => {}
        Some("payment_required") => parts.push("payment required".into()),
        Some("past_due") => parts.push("past due".into()),
        Some(other) => parts.push(other.replace('_', " ")),
    }
    if !parts.is_empty() {
        u.note = Some(parts.join(" · "));
    }
}

async fn fetch_costs(client: &reqwest::Client, base: &str, key: &str, u: &mut Usage) -> Result<(), String> {
    let p = Periods::now();
    p.zero(u);
    let mut page: Option<String> = None;
    loop {
        let mut q: Vec<(&str, String)> = vec![
            ("start_time", p.earliest().timestamp().to_string()),
            ("end_time", p.end.timestamp().to_string()),
            ("limit", "31".into()),
        ];
        if let Some(pg) = &page {
            q.push(("page", pg.clone()));
        }
        let resp = client
            .get(format!("{base}/v1/organization/costs"))
            .query(&q)
            .bearer_auth(key)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let v: Value = check(resp).await?.json().await.map_err(|e| e.to_string())?;

        for bucket in v["data"].as_array().into_iter().flatten() {
            let Some(start) = bucket["start_time"]
                .as_i64()
                .and_then(|t| Utc.timestamp_opt(t, 0).single())
            else {
                continue;
            };
            let usd: f64 = bucket["results"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| parse_num(&r["amount"]["value"]))
                .sum();
            p.add(u, start, usd);
        }

        if v["has_more"].as_bool() == Some(true) {
            page = v["next_page"].as_str().map(String::from);
            if page.is_none() {
                break;
            }
        } else {
            break;
        }
    }
    Ok(())
}

async fn fetch_credits(client: &reqwest::Client, base: &str, key: &str, u: &mut Usage) -> Result<(), String> {
    let resp = client
        .get(format!("{base}/v1/credits"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: Value = check(resp).await?.json().await.map_err(|e| e.to_string())?;
    let data = if v["data"].is_object() { &v["data"] } else { &v };
    let total = parse_num(&data["total_credits"])
        .ok_or("missing total_credits in abliteration.ai response")?;
    let used = parse_num(&data["total_usage"])
        .ok_or("missing total_usage in abliteration.ai response")?;
    let remaining = (total - used).max(0.0);
    u.balance = Some(remaining);
    u.credits_total = Some(total);
    u.credits_used = Some(used);
    u.note = Some("Prepaid credits".into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    fn run_mock(
        handler: impl Fn(&str) -> (&'static str, String) + Send + 'static,
        expected: usize,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for _ in 0..expected {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, body) = handler(path);
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(resp.as_bytes()).unwrap();
            }
        });
        (format!("http://{addr}"), handle)
    }

    fn rt() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn admin_key_reads_balance_and_paginated_costs() {
        let p = Periods::now();
        let today = p.day.timestamp();
        let month_start = p.month.timestamp();
        let (base, handle) = run_mock(
            move |path| {
                if path.starts_with("/v1/organization/balance") {
                    (
                        "200 OK",
                        r#"{"object":"organization.balance","available_usd":"42.50","reserved_usd":"0.10","owed_usd":"0.00","standing_status":"good"}"#.into(),
                    )
                } else if path.contains("page=p2") {
                    (
                        "200 OK",
                        format!(
                            r#"{{"object":"page","data":[{{"start_time":{month_start},"end_time":{},"results":[{{"amount":{{"value":"3.25","currency":"usd"}}}}]}}],"has_more":false,"next_page":null}}"#,
                            month_start + 86400
                        ),
                    )
                } else {
                    (
                        "200 OK",
                        format!(
                            r#"{{"object":"page","data":[{{"start_time":{today},"end_time":{},"results":[{{"amount":{{"value":"1.50","currency":"usd"}}}},{{"amount":{{"value":"0.25","currency":"usd"}}}}]}}],"has_more":true,"next_page":"p2"}}"#,
                            today + 86400
                        ),
                    )
                }
            },
            3,
        );

        let id = "test-ablit-admin";
        forget(id);
        let mut u = Usage::default();
        let client = reqwest::Client::new();
        rt().block_on(fetch_from(&client, &base, id, "admin-key", &mut u))
            .unwrap();
        handle.join().unwrap();

        assert_eq!(u.balance, Some(42.50));
        assert_eq!(u.note.as_deref(), Some("Balance $42.50"));
        assert!((u.day.unwrap() - 1.75).abs() < 1e-6);
        assert!(u.month.unwrap() >= 5.0 - 1e-6);
        assert_eq!(modes().lock().unwrap().get(id), Some(&KeyMode::Admin));
        forget(id);
    }

    #[test]
    fn project_key_falls_back_to_credits_and_caches_mode() {
        let balance_hits = Arc::new(AtomicUsize::new(0));
        let hits = balance_hits.clone();
        let (base, handle) = run_mock(
            move |path| {
                if path.starts_with("/v1/organization/balance") {
                    hits.fetch_add(1, Ordering::SeqCst);
                    ("401 Unauthorized", r#"{"error":{"message":"admin key required"}}"#.into())
                } else if path.starts_with("/v1/credits") {
                    ("200 OK", r#"{"data":{"total_credits":50.0,"total_usage":12.34}}"#.into())
                } else {
                    ("404 Not Found", "{}".into())
                }
            },
            3, // poll 1: balance (401) + credits (200); poll 2: credits (200) only
        );

        let id = "test-ablit-project";
        forget(id);
        let client = reqwest::Client::new();

        let mut u1 = Usage::default();
        rt().block_on(fetch_from(&client, &base, id, "ak_test", &mut u1))
            .unwrap();
        assert!((u1.balance.unwrap() - 37.66).abs() < 1e-6);
        assert_eq!(u1.credits_total, Some(50.0));
        assert_eq!(u1.credits_used, Some(12.34));
        assert_eq!(u1.note.as_deref(), Some("Prepaid credits"));
        assert_eq!(u1.day, None);

        let mut u2 = Usage::default();
        rt().block_on(fetch_from(&client, &base, id, "ak_test", &mut u2))
            .unwrap();
        handle.join().unwrap();

        // Second poll skipped /v1/organization/balance completely.
        assert_eq!(balance_hits.load(Ordering::SeqCst), 1);
        assert!((u2.balance.unwrap() - 37.66).abs() < 1e-6);
        forget(id);
    }

    #[test]
    fn invalid_key_returns_error_and_does_not_cache() {
        let (base, handle) = run_mock(
            |_| ("401 Unauthorized", r#"{"error":{"message":"invalid key"}}"#.into()),
            2,
        );
        let id = "test-ablit-invalid";
        forget(id);
        let client = reqwest::Client::new();
        let mut u = Usage::default();
        let err = rt()
            .block_on(fetch_from(&client, &base, id, "bad", &mut u))
            .unwrap_err();
        handle.join().unwrap();
        assert!(err.contains("HTTP 401"), "{err}");
        assert!(modes().lock().unwrap().get(id).is_none());
    }

    #[test]
    fn clamps_negative_remaining_and_reports_standing_warning() {
        let mut u = Usage::default();
        let bal = serde_json::json!({"available_usd": "0.00", "standing_status": "payment_required"});
        apply_balance(&bal, &mut u);
        assert_eq!(u.balance, Some(0.0));
        assert_eq!(u.note.as_deref(), Some("Balance $0.00 · payment required"));
    }
}
