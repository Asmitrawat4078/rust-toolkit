# Trace Lens

A small Rust CLI that reconstructs a timeline from AI-agent action journals. It is an independent recreation of a **publicly described capability**, not Google's unpublished implementation. It was inspired by [Akshaya Mukkala's account of her Google Detection & Response internship](https://www.linkedin.com/posts/akshaya-mukkala_google-securityengineering-internship-activity-7503514793622855680-kMkC). It can export Chrome-format trace events using [Google Perfetto's documented format](https://perfetto.dev/docs/getting-started/other-formats).

## Try the included synthetic example

```sh
cargo run --locked -- fixtures/demo.jsonl --format html --out report.html
cargo run --locked -- fixtures/demo.jsonl --format perfetto --out timeline.json
cargo test --locked
```

Open `report.html` in a browser, or open `timeline.json` in Perfetto. The example contains 10 events, four completed spans, and three findings: one policy denial, one unfinished action, and one tool error. The review report includes a time-ordered event table, while the trace export visualizes action durations. The JSON report is the default.

To integrate with a Jarvis journal, export one normalized JSON object per line:

```json
{"ts_ms":1000,"run":"r1","span":"a7","action":"workspace.read","phase":"start"}
{"ts_ms":1040,"run":"r1","span":"a7","action":"workspace.read","phase":"ok"}
{"ts_ms":1060,"run":"r1","span":"a8","action":"network.request","phase":"deny","reason_code":"outside_scope"}
```

Use a shared millisecond clock. Phases: `start`, `ok`, `error`, and `deny`. A `deny` may have no prior start. Run and span IDs isolate concurrent actions. Equal timestamps preserve input order. Give deliberate retries fresh span IDs. Label values are limited to ASCII letters, digits, dots, underscores and dashes; use non-sensitive labels, not commands or file paths. The input limit is 100,000 events, 64 MiB total, and 16 KiB per line. Unknown fields are rejected, not collected or forwarded.

- Runs locally: no credentials, packages to run besides the compiled CLI, environment scanning, command execution from logs, or network calls.
- No overwrite: `--out` creates a new file only. Without it, output goes to stdout.
- Exit statuses: 0 for a valid report; 2 for bad input/options/I/O; 3 for findings only if `--fail-on-findings` is set.
- This is not a forensic collection tool, interception system, or production intrusion detector. There is no verified direct adapter for your active Jarvis checkout yet.

Run the independent CLI checks with `cargo build --release --locked` then `python tests/independent_review.py target/release/trace-lens` (use `target\release\trace-lens.exe` on Windows). The non-UTF-8 filename case applies to Unix. See the top-level review report for the test scope and results.
