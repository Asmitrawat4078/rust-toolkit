# README Anything

Generate a README from files you already have. This deterministic Rust CLI looks for project evidence, rearranges what it finds into a useful template, and leaves gaps explicit. It uses no AI model, API key, GitHub login, or network connection at runtime.

## Quickstart

Install Rust and Cargo, open a terminal in this project, then run:

```sh
cargo run --locked -- /path/to/your/project
cargo run --locked -- /path/to/your/project --write
cargo run --locked -- examples/sensors.csv
```

On Windows, use a quoted path such as `"C:/Users/you/source/project"`. A build can download its pinned Rust dependencies; the generator itself runs offline.

The first command previews Markdown on stdout. `--write` creates **README.generated.md** beside the input, never replaces an existing file, and leaves README.md alone. Review the draft, then rename or merge it yourself. Use `--no-visuals` to keep the repository output text-only.

## New in v0.2

Existing setup, usage, and prerequisite sections contribute **labeled excerpts**, including a conservative subset of literal command examples. The source remains authoritative for exact steps. Generated commands and imported excerpts are distinct. An explicit project hint can fill a missing overview:

```toml
# readme-anything.toml, at the project root
[project]
name = "desk-tasks"
description = "Tracks routine maintenance tasks in a local file."
```

For a reusable local command, build with `cargo build --release --locked`. The binary is `target/release/readme-anything` on Unix or `target\release\readme-anything.exe` on Windows.

## What it produces

- **Project folder:** purpose sourced from existing notes or manifest descriptions, tooling with evidence links, candidate setup and test commands where rules apply, named Node scripts, project structure, environment variable names from example files, contribution and license links, and gaps marked explicitly.
- **Single Markdown/text note:** first usable overview paragraph and headings, arranged as a README outline.
- **Single CSV/TSV or JSON/JSONL file:** columns or fields and basic shape, not data values. JSONL inspects the first non-empty record; CSV counts up to 10,000 rows and reports malformed rows instead of presenting them as a reliable total.
- **Other files:** name, format by extension, and size. No ZIP extraction, OCR, binary media analysis or remote URL fetching in this version.

Visuals include a Mermaid folder map, a source-file mix chart, and up to three existing raster images from docs/assets/screenshot folders. The map depicts inventory, not a claim about runtime data flow. [GitHub renders Mermaid in Markdown](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/creating-diagrams). Elsewhere, use the linked structure list if your viewer doesn't render the diagram.

## Detection limits

Recognizes common Rust, Node.js, Python and Go root manifests for setup guidance. Also recognizes evidence files for Java/Gradle, PHP, Ruby, Docker, Make and CMake. It also reports nested components up to three levels deep (up to 12 component folders), with working directories and evidence links. If the scan is capped, point it at an individual component. Common Maven/Gradle wrapper and Xcode project files are recognized. Proposed commands are not executed or verified. It does not invent features, API behavior, versions, benchmarks or license terms.

For folder scans, skips hidden and common generated directories, known sensitive-looking file names and symlinks. Reads selected metadata files rather than dumping source. Real .env files are not read; only names from .env.example or .env.sample are reported. This is not a secret scanner: review copied prose, file names and linked visuals before sharing, especially if the source is private. The budget is 4,096 directory entries, seven directory levels and 1 MiB per parsed file.

## Test

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Try the included folder or notes examples without retrieving any external project. Native Windows execution has not been tested; the package includes a Linux/Windows CI workflow.
