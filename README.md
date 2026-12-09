# Rust Toolkit

Four offline command-line tools for working with project documentation, agent journals, and sensor readings. They run locally without accounts or API keys.

| Tool | Use it to… |
| --- | --- |
| [README Anything](tools/readme-anything) | Generate a README draft, diagram, and file inventory from a project folder or structured file. |
| [README Doctor](tools/readme-doctor) | Find broken local links and stale commands in README examples without running them. |
| [Trace Lens](tools/trace-lens) | Review a normalized AI-agent journal as an HTML timeline or a Perfetto trace. |
| [Wear Reducer](tools/wear-reducer) | Downsample dense sensor readings into min, max, or average buckets. |

## Try the Windows x64 build

[Download the Windows ZIP](downloads/Four-Rust-Tools-Windows-x64.zip), extract it, and double-click **Run.exe** in a tool's folder. Press Enter at the input prompt to use the included sample. To run all samples, double-click **Test All.cmd**. The README Doctor sample intentionally reports broken documentation; that is the expected result.

These binaries are unsigned. [See the full Windows test status](docs/windows-test-results.txt): All four launchers and their included examples passed in separate jobs on GitHub-hosted Windows runners. The same sources were also tested on Linux. A Rust installation is not needed for the packaged executables.

## Build from source

Install Rust and Cargo, then run these commands from your own checkout:

```sh
cargo test --locked --manifest-path tools/readme-anything/Cargo.toml
cargo test --locked --manifest-path tools/readme-doctor/Cargo.toml
cargo test --locked --manifest-path tools/trace-lens/Cargo.toml
cargo test --locked --manifest-path tools/wear-reducer/Cargo.toml
```

Each tool's README has its inputs, command examples, and known limitations. Builds may download dependencies the first time; the tools themselves run offline.

## Verification

- 34 project tests and 19 launcher/workflow checks passed on Linux for the packaged source.
- [README Anything benchmark](tools/readme-anything/BENCHMARK.md): tested v0.1 and v0.2 against the same eight fresh public repositories.
- [Reviewed Rust projects](docs/review-results.md): independent AI test results for Wear Reducer and Trace Lens, including the Python comparison and Google Perfetto import. Not an external human audit.

## Source and attribution

Wear Reducer is a scoped port of a [Google Wear OS internship project](https://github.com/googleinterns/power-data-graphing-intern-2020); see its [Apache 2.0 license](tools/wear-reducer/LICENSE). Trace Lens is an independent implementation inspired by publicly described work and is not a Google project. The Windows ZIP includes dependency licenses. No blanket license has been added for the rest of the repository.
