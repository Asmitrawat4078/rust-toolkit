# README Doctor

A Rust CLI for maintainers who want to catch stale quickstarts before a new contributor finds them. It highlights exact README line numbers and can fail a pull request when a documented command or file no longer matches the repository.

## Run locally

Install Rust/Cargo, then open a terminal in this project:

```sh
cargo run --locked -- demo
cargo run --locked -- /path/to/your/repo --doc README.md
cargo test --locked
```

On Windows PowerShell, use a quoted path such as `"C:/Users/you/source/my repo"`. The first command intentionally exits 1: the bundled demo contains three mistakes. The first Cargo build may download pinned dependencies. Scanning itself runs offline, does not execute README commands, and does not change the target repository.

## What it checks

| README example | Check |
| --- | --- |
| `npm run setup`, `pnpm run setup`, `yarn run setup`, `bun run setup` | Named script appears in the nearest repository package manifest. |
| `cargo run --bin mytool` | A standalone Cargo package declares or auto-discovers the named binary. |
| `python scripts/setup.py`, `node scripts/start.js`, `bash scripts/install.sh` | Literal source file exists. Common generated folders are skipped. |
| Relative Markdown links and images | Target file or directory exists relative to the document. |
| `npx mytool` with an explicit contract | The required subcommand exists and is documented. |

Shell commands start at the repository root in each `bash`, `sh`, `shell`, or `zsh` fence. Literal `cd` and `&&` are supported; links resolve relative to the document. Contract checks also work on simple, unquoted YAML `run:` lines. Pass `--config .readme-doctor.json` to opt in to contracts:

```json
{"commands":{"mytool":{"subcommands":["audit","report"]}}}
```

For CI, use `--format github` to emit line annotations, or `--format json` for structured output. Exit 0 means no findings in supported checks, 1 means findings, and 2 means the check could not run. Copy or adapt the bundled GitHub Actions job.

## Real repository trial

In a read-only checkout of [agent-cost-audit](https://github.com/Asmitrawat4078/agent-cost-audit/blob/bc7234d/README.md), I supplied the contract from its documented source entry point (`audit` or `runs`). It flagged four examples: three install examples and one CI example that do not name a valid subcommand. The example contract and observed output are in `demo/real-repo`. No upstream files were changed. The tool does not inspect what any npm registry version accepts.

## Boundaries

This is a static check, not a smoke test and not an installation or build checker. It doesn't follow remote links, check heading anchors, evaluate shell variables, run scripts, infer arbitrary CLI grammars, or resolve Cargo workspace selections. It checks presence rather than whether a script compiles or runs. Simple YAML examples are recognized without interpreting the whole workflow. Run the actual quickstart in CI against a clean checkout as a separate test when execution is appropriate.
