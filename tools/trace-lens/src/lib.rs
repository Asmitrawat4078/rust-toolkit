use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, io::BufRead};

const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
const MAX_LINE: usize = 16 * 1024;
const MAX_EVENTS: usize = 100_000;
const MAX_TIMESTAMP: u64 = 8_640_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Start,
    Ok,
    Error,
    Deny,
}

impl Phase {
    fn text(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Deny => "deny",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub ts_ms: u64,
    pub run: String,
    pub span: String,
    pub action: String,
    pub phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub run: String,
    pub span: String,
    pub action: String,
    pub ts_ms: u64,
    pub reason_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Span {
    pub run: String,
    pub span: String,
    pub action: String,
    pub start_ms: u64,
    pub duration_ms: u64,
    pub outcome: Phase,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u8,
    pub events: Vec<Event>,
    pub spans: Vec<Span>,
    pub findings: Vec<Finding>,
}

fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

// Read one bounded line without letting an arbitrarily large line allocate memory.
fn read_line<R: BufRead>(reader: &mut R, v: &mut Vec<u8>) -> std::io::Result<bool> {
    v.clear();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(!v.is_empty());
        }
        let newline = chunk.iter().position(|&x| x == b'\n');
        let n = newline.map_or(chunk.len(), |i| i + 1);
        if v.len() + n > MAX_LINE {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "line exceeds 16 KiB",
            ));
        }
        v.extend_from_slice(&chunk[..n]);
        reader.consume(n);
        if newline.is_some() {
            return Ok(true);
        }
    }
}

pub fn parse(mut reader: impl BufRead) -> Result<Vec<Event>, String> {
    let mut events = Vec::new();
    let mut bytes = Vec::new();
    let mut line = 0usize;
    let mut total = 0usize;
    loop {
        line += 1;
        if !read_line(&mut reader, &mut bytes).map_err(|e| format!("line {line}: {e}"))? {
            break;
        }
        total += bytes.len();
        if total > MAX_INPUT_BYTES {
            return Err(format!("line {line}: input exceeds 64 MiB"));
        }
        if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if events.len() == MAX_EVENTS {
            return Err(format!("line {line}: more than {MAX_EVENTS} events"));
        }
        // Do not echo raw input or deserializer details: rejected text can be sensitive.
        let e: Event = serde_json::from_slice(&bytes)
            .map_err(|_| format!("line {line}: invalid event schema"))?;
        if e.ts_ms > MAX_TIMESTAMP
            || !valid_label(&e.run)
            || !valid_label(&e.span)
            || !valid_label(&e.action)
            || e.reason_code.as_deref().is_some_and(|v| !valid_label(v))
        {
            return Err(format!("line {line}: invalid timestamp or label"));
        }
        events.push(e);
    }
    if events.is_empty() {
        return Err("no events found".to_string());
    }
    Ok(events)
}

pub fn analyze(mut events: Vec<Event>) -> Report {
    events.sort_by_key(|e| e.ts_ms); // Stable ordering for events with the same timestamp.
    let mut pending = BTreeMap::new();
    let mut terminal = BTreeMap::new();
    let mut spans = Vec::new();
    let mut findings = Vec::new();
    let mut flag = |e: &Event, code| {
        findings.push(Finding {
            code,
            run: e.run.clone(),
            span: e.span.clone(),
            action: e.action.clone(),
            ts_ms: e.ts_ms,
            reason_code: e.reason_code.clone(),
        });
    };
    for e in &events {
        let key = (e.run.as_str(), e.span.as_str());
        if e.phase == Phase::Deny {
            flag(e, "policy_denied");
        }
        if e.phase == Phase::Error {
            flag(e, "tool_error");
        }
        if terminal.contains_key(&key) {
            flag(
                e,
                if e.phase == Phase::Start {
                    "reused_span"
                } else {
                    "duplicate_result"
                },
            );
            continue;
        }
        if e.phase == Phase::Start {
            match pending.entry(key) {
                std::collections::btree_map::Entry::Occupied(_) => flag(e, "duplicate_start"),
                std::collections::btree_map::Entry::Vacant(v) => {
                    v.insert(e);
                }
            }
        } else if let Some(start) = pending.get(&key) {
            if start.action != e.action {
                flag(e, "action_mismatch");
                continue;
            }
            spans.push(Span {
                run: e.run.clone(),
                span: e.span.clone(),
                action: e.action.clone(),
                start_ms: start.ts_ms,
                duration_ms: e.ts_ms - start.ts_ms,
                outcome: e.phase,
            });
            pending.remove(&key);
            terminal.insert(key, ());
        } else if e.phase != Phase::Deny {
            flag(e, "orphan_result");
        } else {
            // A policy denial can happen before a tool is started.
            terminal.insert(key, ());
        }
    }
    for start in pending.values() {
        flag(start, "unfinished_span");
    }
    spans.sort_by_key(|s| s.start_ms);
    findings.sort_by_key(|f| f.ts_ms);
    Report {
        schema_version: 1,
        events,
        spans,
        findings,
    }
}

fn for_each_trace_event<E>(
    report: &Report,
    mut emit: impl FnMut(Value) -> Result<(), E>,
) -> Result<(), E> {
    let origin = report.events.first().map_or(0, |e| e.ts_ms);
    let mut pids = BTreeMap::new();
    let mut tids = BTreeMap::new();
    for e in &report.events {
        let next = pids.len() + 1;
        let pid = match pids.entry(&e.run) {
            std::collections::btree_map::Entry::Occupied(o) => *o.get(),
            std::collections::btree_map::Entry::Vacant(v) => {
                emit(
                    json!({"ph":"M","name":"process_name","pid":next,"tid":0,"args":{"name":e.run}}),
                )?;
                *v.insert(next)
            }
        };
        let next = tids.len() + 1;
        let tid = match tids.entry((&e.run, &e.span)) {
            std::collections::btree_map::Entry::Occupied(o) => *o.get(),
            std::collections::btree_map::Entry::Vacant(v) => {
                emit(
                    json!({"ph":"M","name":"thread_name","pid":pid,"tid":next,"args":{"name":e.span}}),
                )?;
                *v.insert(next)
            }
        };
        emit(json!({
            "ph":"i","s":"t","pid":pid,"tid":tid,"ts":(e.ts_ms-origin)*1000,
            "name":e.phase.text(),"cat":"journal","args":{"action":e.action,"reason_code":e.reason_code},
        }))?;
    }
    for s in &report.spans {
        emit(
            json!({"ph":"X","cat":"agent_action","name":s.action,"pid":pids[&s.run],
            "tid":tids[&(&s.run,&s.span)],"ts":(s.start_ms-origin)*1000,"dur":s.duration_ms*1000,
            "args":{"outcome":s.outcome,"span":s.span}}),
        )?;
    }
    Ok(())
}
pub fn chrome_trace(report: &Report) -> Vec<Value> {
    let mut out = Vec::new();
    let result: Result<(), std::convert::Infallible> = for_each_trace_event(report, |event| {
        out.push(event);
        Ok(())
    });
    match result {
        Ok(()) => out,
        Err(x) => match x {},
    }
}

pub fn write_chrome_trace(report: &Report, mut out: impl std::io::Write) -> std::io::Result<()> {
    out.write_all(b"[")?;
    let mut first = true;
    for_each_trace_event(report, |event| -> std::io::Result<()> {
        if !first {
            out.write_all(b",")?;
        }
        first = false;
        out.write_all(b"\n")?;
        serde_json::to_writer(&mut out, &event)?;
        Ok(())
    })?;
    out.write_all(b"\n]")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn html(report: &Report) -> String {
    use std::fmt::Write;
    let mut h = String::from(
        r#"<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'"><title>Trace Lens | Agent activity report</title>
<style>:root{color-scheme:dark;font-family:system-ui,sans-serif;background:#10141c;color:#ecf2fb}body{max-width:1040px;margin:0 auto;padding:clamp(16px,5vw,60px)}small{color:#78e3cd;letter-spacing:.14em}h1{font-size:clamp(2.2rem,8vw,4rem);margin:.2em 0}p{color:#aabbd2}.stats{display:flex;flex-wrap:wrap;gap:12px;margin:24px 0}.stats div{flex:1;min-width:110px;border:1px solid #354257;background:#18212d;border-radius:14px;padding:15px}.stats b{display:block;font-size:1.7rem;color:#78e3cd}.wrap{overflow:auto;border:1px solid #354257;border-radius:12px;margin-bottom:30px}table{text-align:left;border-collapse:collapse;width:100%;min-width:520px}th,td{border-bottom:1px solid #303d4f;padding:.75em;vertical-align:top}th{background:#1e2a38}tbody tr:nth-child(even){background:#151c27}code{color:#ffc18c}footer{color:#aabbd2}</style>
<main><small>TRACE LENS • LOCAL JOURNAL</small><h1>Agent activity</h1><p>A read-only timeline of what the agent attempted, what completed, and what needs review.</p>"#,
    );
    let runs = report
        .events
        .iter()
        .map(|e| &e.run)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let _ = write!(h, "<section class=stats aria-label=Summary><div><b>{runs}</b>Runs</div><div><b>{}</b>Events</div><div><b>{}</b>Completed spans</div><div><b>{}</b>Findings</div></section>", report.events.len(), report.spans.len(), report.findings.len());
    h.push_str("<h2>Review findings</h2><div class=wrap><table><thead><tr><th>Time (ms)</th><th>Finding</th><th>Run / span</th><th>Action</th><th>Reason</th></tr></thead><tbody>");
    for f in &report.findings {
        let _ = write!(
            h,
            "<tr><td>{}</td><td><code>{}</code></td><td>{} / {}</td><td>{}</td><td>{}</td></tr>",
            f.ts_ms,
            f.code,
            esc(&f.run),
            esc(&f.span),
            esc(&f.action),
            esc(f.reason_code.as_deref().unwrap_or("—"))
        );
    }
    if report.findings.is_empty() {
        h.push_str("<tr><td colspan=5>No findings in this input.</td></tr>");
    }
    h.push_str("</tbody></table></div><h2>Event timeline</h2><div class=wrap><table><thead><tr><th>Time (ms)</th><th>Run / span</th><th>Action</th><th>Phase</th><th>Reason</th></tr></thead><tbody>");
    for e in &report.events {
        let _ = write!(
            h,
            "<tr><td>{}</td><td>{} / {}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            e.ts_ms,
            esc(&e.run),
            esc(&e.span),
            esc(&e.action),
            e.phase.text(),
            esc(e.reason_code.as_deref().unwrap_or("—"))
        );
    }
    h.push_str("</tbody></table></div><footer>Findings describe this journal only. They do not prove that activity outside the journal was absent.</footer></main></html>");
    h
}
