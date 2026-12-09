use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Fixture(PathBuf);
static NEXT: AtomicUsize = AtomicUsize::new(0);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "readme-doctor-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn add(&self, name: &str, s: &str) {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        run(&self.0, args)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_readme-doctor"))
        .arg(path)
        .args(args)
        .output()
        .unwrap()
}
fn codes(output: &Output) -> Vec<(u64, String)> {
    let v: Value = serde_json::from_slice(&output.stdout).unwrap();
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["line"].as_u64().unwrap(),
                f["code"].as_str().unwrap().into(),
            )
        })
        .collect()
}
#[test]
fn tests_real_fenced_demo_and_location() {
    let o = run(Path::new("demo"), &["--format", "json"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        codes(&o),
        vec![
            (3, "broken_local_link".into()),
            (7, "missing_package_script".into()),
            (8, "missing_script_file".into())
        ]
    );
}
#[test]
fn windows_line_endings_preserve_fenced_command_locations() {
    let fixture = Fixture::new();
    let lf = "# Demo\n\n```bash\npython absent.py\npython another.py\n```\n";
    fixture.add("README.md", lf);
    let unix = fixture.run(&["--format", "json"]);
    fixture.add("README.md", &lf.replace('\n', "\r\n"));
    let windows = fixture.run(&["--format", "json"]);
    assert_eq!(windows.status.code(), Some(1));
    assert_eq!(
        codes(&windows),
        vec![
            (4, "missing_script_file".into()),
            (5, "missing_script_file".into())
        ]
    );
    assert_eq!(windows.stdout, unix.stdout);
}
#[test]
fn cd_chain_root_reset_ancestor_and_quoted_path() {
    let p = Fixture::new();
    p.add("package.json", r#"{"scripts":{"root":"echo root"}}"#);
    p.add(
        "nested folder/package.json",
        r#"{"scripts":{"test":"echo test"}}"#,
    );
    p.add("nested folder/sub/good.py", "");
    p.add("README.md","~~~bash\ncd 'nested folder/sub' && npm run test\npython good.py\n~~~\n```sh\nnpm run root\n```\n");
    let o = p.run(&["--format", "json"]);
    assert!(o.status.success());
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["checks"], 3);
}
#[test]
fn contract_works_on_shell_and_literal_ci_snippets() {
    let p = Fixture::new();
    p.add(
        "settings.json",
        r#"{"commands":{"demo-cli":{"subcommands":["audit","runs"]}}}"#,
    );
    p.add("README.md","```bash\nnpx demo-cli\nnpx demo-cli audit .\ndemo-cli --help\n```\n```yaml\n  run: npx demo-cli --misspelled\n  run: |\n    npx demo-cli\n```\n");
    let o = p.run(&["--config", "settings.json", "--format", "json"]);
    assert_eq!(
        codes(&o),
        vec![
            (2, "missing_subcommand".into()),
            (7, "missing_subcommand".into())
        ]
    );
}
#[test]
fn cargo_supports_discovery_and_explicit_names() {
    let p = Fixture::new();
    p.add("Cargo.toml","[package]\nname='sample'\nversion='0.1.0'\n[[bin]]\nname='manual'\npath='src/default.rs'\n");
    p.add("src/main.rs", "");
    p.add("src/bin/helper/main.rs", "");
    p.add("src/default.rs", "");
    p.add("README.md","```sh\ncargo run --bin helper\ncargo run --bin=sample\ncargo run --bin manual\ncargo run --bin nope\ncargo run -p other --bin unmodelled\ncargo run -- --bin forwarded\n```");
    assert_eq!(
        codes(&p.run(&["--format", "json"])),
        vec![(5, "missing_cargo_binary".into())]
    );
}
#[test]
fn resolves_document_relative_encoded_paths_and_ignores_remote_links() {
    let p = Fixture::new();
    p.add("docs/Guide Home.md", "");
    p.add("docs/start.md","[ok](Guide%20Home.md#heading)\n![bad](missing.png?cache=1)\n[external](https://example.com/not-found)\n[heading](#header)\n[skip](../../outside.md)\n");
    let o = p.run(&["--doc", "docs/start.md", "--format", "json"]);
    assert_eq!(codes(&o), vec![(2, "broken_local_link".into())]);
    assert_eq!(p.run(&["--doc", "../README.md"]).status.code(), Some(2));
}
#[test]
fn unsupported_and_untrusted_snippets_are_never_executed() {
    let p = Fixture::new();
    p.add(
        "package.json",
        r#"{"scripts":{"build":"node writes_files.js"}}"#,
    );
    p.add("README.md","```bash\nnpm run build\nnode dist/index.js\nnpm run none | cat\n```\n```powershell\nnpm run absent\n```\n");
    let o = p.run(&["--format", "json"]);
    assert!(o.status.success(), "{:?}", o);
    assert_eq!(
        serde_json::from_slice::<Value>(&o.stdout).unwrap()["checks"],
        1
    );
    assert!(!p.0.join("writes_files.js").exists());
}
#[test]
#[cfg(unix)]
fn refuses_linked_docs_and_manifests_outside_the_repo() {
    use std::os::unix::fs::symlink;
    let external = Fixture::new();
    external.add("secret.md", "[a](never.md)");
    external.add("package.json", r#"{"scripts":{"build":"secret"}}"#);
    let p = Fixture::new();
    symlink(external.0.join("secret.md"), p.0.join("README.md")).unwrap();
    assert_eq!(p.run(&[]).status.code(), Some(2));
    p.add("local.md", "```sh\nnpm run build\n```\n");
    symlink(external.0.join("package.json"), p.0.join("package.json")).unwrap();
    let o = p.run(&["--doc", "local.md", "--format", "json"]);
    assert_eq!(codes(&o), vec![(2, "missing_package_json".into())]);
    assert!(!String::from_utf8(o.stdout).unwrap().contains("secret"));
}
#[test]
fn emits_ci_annotations_and_explicit_errors() {
    let o = run(Path::new("demo"), &["--format", "github"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8(o.stdout)
        .unwrap()
        .contains("::error file=README.md,line=3,title=broken_local_link::"));
    assert_eq!(
        run(Path::new("demo"), &["--format", "--doc"]).status.code(),
        Some(2)
    );
}
