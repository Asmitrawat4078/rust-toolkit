# Independent review: Google Projects in Rust

## Verdict

Both projects are ready to show as **offline portfolio CLIs** within the Linux-tested scope. Two separate AI reviewers, neither responsible for implementation, each evaluated a baseline and checked the fixes with their own tests. This was not a human audit or a production certification. Nothing was sent to an external reviewer.

## Wear Reducer

| Check | Baseline | Revised |
|---|---:|---:|
| Independent Python/Rust parity | 2,520 / 2,616 | 2,616 / 2,616 |
| Independent CLI contract | 7 / 11 | 11 / 11 |
| Original Python replay | 526 / 526 | 526 / 526 |

- **Wrong mean on large integers:** The baseline rounded the sum to a float before dividing. The Rust fix rounds the integer ratio once, to nearest-even binary64. One failing timestamp was 6,632,304,476,494,787; the Python oracle and the new Rust output both give 6,632,304,476,494,786.
- **Range check:** Out-of-range integers can no longer pass because float conversion rounds them onto the boundary.
- **Path handling:** The CLI opens valid non-UTF-8 Unix file paths without panicking.
- **Volume check:** A 250,000-record synthetic file yielded the expected 15,625 buckets. This is not a claim of exhaustive parity or a Python/Rust speed comparison.

Reproduce from the `wear-reducer` directory after building the release binary and saving the reviewed, pinned Python oracle linked in its README:

```sh
cargo test --locked
cargo build --release --locked
python tests/parity.py --binary target/release/wear-reducer --oracle /path/to/downsample.py
python tests/independent_review.py --binary target/release/wear-reducer --oracle /path/to/downsample.py
```

## Trace Lens

- **Baseline: 4/8 independent test groups. Revised: 8/8.** Groups include 60 seeded timeline scenarios, equal timestamp ordering, format checks, malformed input, and the new regressions.
- **Input handling:** No crash on valid non-UTF-8 Unix paths. Ambiguous output paths and repeated flags now fail instead of silently creating a file or replacing a setting. A 64 MiB whole-input limit now includes blank lines.
- **Perfetto compatibility:** Google Perfetto Trace Processor v59.1 imported all 14 expected timeline rows, including four verified action durations. The fixture is included.
- **Perfetto performance:** Streamed file generation instead of keeping a full JSON event tree in memory. On the same synthetic fixture of 100,000 events and 50,000 spans, three Linux release runs per build (output discarded) gave median peak memory of **404.5 MiB → 33.4 MiB** and median elapsed time of **0.901 s → 0.303 s**. These are single-host measurements, not general guarantees.

Reproduce from the `trace-lens` directory:

```sh
cargo test --locked
cargo build --release --locked
python tests/independent_review.py target/release/trace-lens
cargo run --release --locked -- fixtures/demo.jsonl --format perfetto --out timeline.json
```

Run the same Rust commands on Windows and specify the `.exe` path for the Python checks. Native Windows execution was **not** verified here. The Windows/Linux CI workflow is included but was not run on GitHub. No real Jarvis journal was used; there is no verified Jarvis adapter yet.
