use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_trace-lens"))
}
fn demo() -> &'static str {
    "fixtures/demo.jsonl"
}
fn via_stdin(input: &str) -> std::process::Output {
    let mut child = tool()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
#[test]
fn sorts_reused_ids_by_run_and_reports_review_findings() {
    let o = tool().arg(demo()).output().unwrap();
    assert!(o.status.success());
    let j: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["events"][0]["ts_ms"], 1000);
    assert_eq!(j["events"].as_array().unwrap().len(), 10);
    assert_eq!(j["spans"].as_array().unwrap().len(), 4);
    assert_eq!(j["spans"][2]["run"], "review-02");
    assert_eq!(j["spans"][2]["duration_ms"], 120);
    let codes: Vec<_> = j["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["policy_denied", "unfinished_span", "tool_error"]);
}
#[test]
fn rejects_payload_without_echoing_it() {
    let o = via_stdin(
        r#"{"ts_ms":1,"run":"abc","span":"a","action":"read","phase":"ok","payload":"secret-fixture-70321"}"#,
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("line 1") && !err.contains("secret-fixture-70321"));
}
#[test]
fn handles_duplicate_mismatch_and_orphan() {
    let row = |t, s, a, p| {
        format!("{{\"ts_ms\":{t},\"run\":\"x\",\"span\":\"{s}\",\"action\":\"{a}\",\"phase\":\"{p}\"}}\n")
    };
    let raw = [
        row(1, 1, "read", "start"),
        row(2, 1, "read", "start"),
        row(3, 1, "other", "ok"),
        row(4, 1, "read", "ok"),
        row(5, 1, "read", "ok"),
        row(6, 2, "read", "ok"),
        row(7, 1, "read", "start"),
    ]
    .concat();
    let o = via_stdin(&raw);
    assert!(o.status.success());
    let j: Value = serde_json::from_slice(&o.stdout).unwrap();
    let codes: Vec<_> = j["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].as_str().unwrap())
        .collect();
    assert_eq!(
        codes,
        [
            "duplicate_start",
            "action_mismatch",
            "duplicate_result",
            "orphan_result",
            "reused_span"
        ]
    );
}
#[test]
fn produces_static_html_and_perfetto_slices() {
    let o = tool().args([demo(), "--format", "html"]).output().unwrap();
    let h = String::from_utf8(o.stdout).unwrap();
    assert!(o.status.success() && h.contains("Agent activity") && h.contains("outside_scope"));
    assert!(!h.contains("<script"));
    let o = tool()
        .args([demo(), "--format", "perfetto"])
        .output()
        .unwrap();
    assert!(o.status.success());
    let j: Vec<Value> = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j.iter().filter(|e| e["ph"] == "X").count(), 4);
    assert!(j
        .iter()
        .any(|e| e["ph"] == "X" && e["ts"] == 220000 && e["dur"] == 120000));
}
#[test]
fn never_overwrites_input_and_exits_three_on_findings_when_requested() {
    let o = tool().args([demo(), "--out", demo()]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(demo()).unwrap().lines().count(), 10);
    let o = tool()
        .args([demo(), "--fail-on-findings"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(3));
    assert!(!o.stdout.is_empty());
}
#[test]
fn refuses_empty_and_oversize_inputs() {
    let o = via_stdin("\n ");
    assert_eq!(o.status.code(), Some(2));
    let over = " ".repeat(16385);
    let o = via_stdin(&over);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8(o.stderr).unwrap().contains("16 KiB"));
}
