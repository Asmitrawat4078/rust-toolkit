# Wear Reducer

A Rust port of the batch reduction routine in [Google's 2020 Wear OS internship project](https://github.com/googleinterns/power-data-graphing-intern-2020). The original Python routine and this implementation are separate from the Wear OS app, graphing backend, and cloud deployment. Original project copyright 2020 Google LLC; Apache-2.0.

## Run on Windows, Linux, or macOS with Rust and Cargo

```sh
cargo run --locked -- avg 2 demo.json
# [[50,3.0,"SYS"],[250,1.5,"SYS"],[400,9.0,"SYS"]]
cargo run --locked -- max 2 demo.json
cargo test --locked
```

Each record is `[timestamp,power,channel]`. Buckets follow input order: no sort, grouping, or time interpolation. `min` and `max` keep the complete first tied record. `avg` keeps the first channel label, truncates the mean timestamp toward zero and rounds mean power to four decimal places. A partial last bucket is used, factors ≤1 are pass-through, and invalid strategies exit 2. Keep input per channel unless you deliberately want positional buckets across channels. The CLI adds finite JSON value/range and file-size validation; this is not a full service port.

## Verify Python/Rust parity

Build with `cargo build --release --locked`. Review and save [the Python oracle at the pinned upstream revision](https://github.com/googleinterns/power-data-graphing-intern-2020/blob/a884eb14e491f12d3d1651aec50ef6f36b5b94bc/backend/downsample.py), then run:

```sh
python tests/parity.py --binary target/release/wear-reducer --oracle /path/to/downsample.py
```

On Windows use `target\release\wear-reducer.exe` for the binary. This is direct black-box replay on a finite fixture set, not a claim of parity for every possible Python input or of a speedup. No personal device data, Docker, or cloud runtime is required. The initial Cargo build may download dependencies.

The independent reviewer also supplied `tests/independent_review.py`. Run it with the same two arguments as `parity.py`; it adds large-integer and CLI edge cases. See the top-level review report.
