mod recover;
use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};
const PATH_ESCAPE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'%')
    .add(b'#')
    .add(b'?')
    .add(b'(')
    .add(b')')
    .add(b'<')
    .add(b'>')
    .add(b'"')
    .add(b'\\')
    .add(b'[')
    .add(b']')
    .add(b':');
const MAX_FILE: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 7;

#[derive(Default)]
struct Inventory {
    files: Vec<String>,
    dirs: Vec<String>,
    visited: usize,
    truncated: bool,
    unreadable: usize,
}
#[derive(Default)]
struct Facts {
    name: Option<String>,
    purpose: Option<(String, String)>,
    stack: Vec<(String, String)>,
    quick: Vec<(String, String)>,
    scripts: Vec<String>,
    source_heads: Vec<String>,
    source_doc: Option<String>,
    source_title: Option<String>,
    excerpts: Vec<recover::Section>,
    env: Vec<String>,
    license: Option<String>,
}

fn name_part(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Project".into())
}
fn sanitized_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(160).collect();
    if s.trim().is_empty() {
        "Untitled".into()
    } else {
        s
    }
}
fn md(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().take(1200) {
        if c.is_control() {
            out.push(' ');
            continue;
        }
        if c == '&' {
            out.push_str("&amp;");
            continue;
        }
        if c == '<' {
            out.push_str("&lt;");
            continue;
        }
        if c == '>' {
            out.push_str("&gt;");
            continue;
        }
        if "\\`*_{}[]()#|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
fn rel_href(s: &str) -> String {
    s.split('/')
        .map(|p| utf8_percent_encode(p, PATH_ESCAPE).to_string())
        .collect::<Vec<_>>()
        .join("/")
}
fn linked(s: &str) -> String {
    format!("[{}]({})", md(s), rel_href(s))
}
fn risky(n: &str) -> bool {
    let lower = n.to_ascii_lowercase();
    lower == ".env"
        || (lower.starts_with(".env.") && !matches!(lower.as_str(), ".env.example" | ".env.sample"))
        || [
            "secret",
            "credential",
            "password",
            "token",
            "id_rsa",
            "id_ed25519",
            "wallet",
            "private_key",
            "service-account",
            "api_key",
            "apikey",
        ]
        .iter()
        .any(|x| lower.contains(x))
        || [".pem", ".p12", ".key", ".pfx", ".kdbx", ".keystore"]
            .iter()
            .any(|x| lower.ends_with(x))
}
fn ignored(n: &str) -> bool {
    (n.starts_with('.') && !matches!(n, ".env.example" | ".env.sample"))
        || matches!(
            n,
            "target"
                | "node_modules"
                | "dist"
                | "build"
                | "coverage"
                | "vendor"
                | "__pycache__"
                | "venv"
                | "README.generated.md"
        )
        || risky(n)
}
fn inventory(root: &Path) -> Inventory {
    fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut Inventory) {
        if depth > MAX_DEPTH || out.visited >= MAX_ENTRIES {
            out.truncated = true;
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            out.unreadable += 1;
            return;
        };
        let mut batch = Vec::new();
        // An oversized directory is omitted whole rather than relying on system iteration order.
        for entry in entries {
            out.visited += 1;
            if out.visited > MAX_ENTRIES {
                out.truncated = true;
                return;
            }
            match entry {
                Ok(e) => batch.push(e),
                Err(_) => out.unreadable += 1,
            }
        }
        batch.sort_by_key(|e| e.file_name());
        for entry in batch {
            let name = entry.file_name().to_string_lossy().into_owned();
            if ignored(&name) {
                continue;
            }
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            match entry.file_type() {
                Ok(t) if t.is_dir() => {
                    out.dirs.push(rel.clone());
                    walk(&entry.path(), &rel, depth + 1, out);
                }
                Ok(t) if t.is_file() => out.files.push(rel),
                Ok(_) => {}
                Err(_) => out.unreadable += 1,
            }
        }
    }
    let mut out = Inventory::default();
    walk(root, "", 0, &mut out);
    out.files.sort();
    out.dirs.sort();
    out
}
fn real(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    for name in rel.split('/') {
        if name.is_empty() || matches!(name, "." | "..") {
            return None;
        }
        p.push(name);
        let meta = fs::symlink_metadata(&p).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
    }
    Some(p)
}
fn text(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let mut b = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_FILE + 1)
        .read_to_end(&mut b)
        .ok()?;
    if b.len() as u64 > MAX_FILE {
        return None;
    }
    let s = String::from_utf8(b).ok()?;
    Some(s.strip_prefix('\u{feff}').unwrap_or(&s).to_string())
}
fn read(root: &Path, rel: &str) -> Option<String> {
    real(root, rel).and_then(|p| text(&p))
}
fn path_file(root: &Path, rel: &str) -> bool {
    real(root, rel).is_some_and(|p| p.is_file())
}
fn path_dir(root: &Path, rel: &str) -> bool {
    real(root, rel).is_some_and(|p| p.is_dir())
}
fn compact(s: &str, max: usize) -> Option<String> {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = s.to_ascii_lowercase();
    if s.is_empty()
        || lower.contains("-----begin")
        || [
            "password=",
            "secret=",
            "token=",
            "api_key=",
            "ghp_",
            "sk-proj-",
            "sk_live_",
        ]
        .iter()
        .any(|x| lower.contains(x))
    {
        return None;
    }
    Some(s.chars().take(max).collect())
}
fn notes(s: &str) -> (Option<String>, Vec<String>) {
    let mut fence = None;
    let mut heads = Vec::new();
    let mut para = Vec::new();
    let mut got = false;
    let mut html_comment = false;
    for raw in s.lines().take(240) {
        let l = raw.trim();
        if l.starts_with("<!--") {
            html_comment = true;
        }
        if html_comment {
            if l.contains("-->") {
                html_comment = false;
            }
            continue;
        }
        if l.starts_with("```") || l.starts_with("~~~") {
            let mark = &l[..3];
            if fence == Some(mark) {
                fence = None;
            } else if fence.is_none() {
                fence = Some(mark);
            }
            if !para.is_empty() {
                got = true;
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let h = l.trim_start_matches('#');
        if h.len() != l.len() && h.starts_with(' ') {
            if let Some(n) = compact(h, 95) {
                if heads.len() < 12 {
                    heads.push(n);
                }
            }
            if !para.is_empty() {
                got = true;
            }
            continue;
        }
        if l.is_empty() {
            if !para.is_empty() {
                got = true;
            }
            continue;
        }
        if got
            || l.starts_with(['<', '!', '[', '|', '>', '-', '*'])
            || l.contains("](")
            || l.contains("://")
        {
            continue;
        }
        if l.split_whitespace().count() >= 4 && !l.starts_with(['{', '[']) {
            if let Some(p) = compact(l, 270) {
                para.push(p);
            }
            if para.len() >= 3 {
                got = true;
            }
        }
    }
    (compact(&para.join(" "), 500), heads)
}
fn metadata_value(f: &mut Facts, name: Option<&str>, desc: Option<&str>, source: &str) {
    if f.name.is_none() {
        f.name = name.and_then(|v| compact(v, 100));
    }
    if f.purpose.is_none() {
        f.purpose = desc
            .and_then(|v| compact(v, 500))
            .map(|v| (v, source.into()));
    }
}
fn parse_environment(s: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in s.lines() {
        let l = line.trim().strip_prefix("export ").unwrap_or(line.trim());
        if let Some((key, _)) = l.split_once('=') {
            let k = key.trim();
            if !k.is_empty()
                && k.len() < 81
                && !k.starts_with(|c: char| c.is_ascii_digit())
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                keys.push(k.to_owned());
            }
        }
    }
    keys.sort();
    keys.dedup();
    keys.truncate(40);
    keys
}
fn collect(root: &Path) -> Facts {
    let mut f = Facts::default();
    if let Some(p) =
        read(root, "readme-anything.toml").and_then(|s| toml::from_str::<toml::Value>(&s).ok())
    {
        if let Some(v) = p.get("project") {
            metadata_value(
                &mut f,
                v.get("name").and_then(toml::Value::as_str),
                v.get("description").and_then(toml::Value::as_str),
                "readme-anything.toml",
            );
        }
    }
    for rel in [
        "README.md",
        "README",
        "Readme.md",
        "readme.md",
        "README.markdown",
        "README.txt",
        "README.rst",
        "ABOUT.md",
        "PROJECT.md",
        "docs/index.md",
    ] {
        let Some(content) = read(root, rel) else {
            continue;
        };
        let doc = recover::extract(&content, &name_part(root));
        if f.source_doc.is_none() && (!doc.headings.is_empty() || !doc.excerpts.is_empty()) {
            f.source_doc = Some(rel.into());
            f.source_title = doc.title;
            f.source_heads = doc.headings;
            f.excerpts = doc.excerpts;
        }
        if f.purpose.is_none() {
            f.purpose = doc
                .purpose
                .or_else(|| notes(&content).0)
                .map(|p| (p, rel.into()));
        }
    }
    if let Some(v) = read(root, "Cargo.toml").and_then(|s| toml::from_str::<toml::Value>(&s).ok()) {
        if v.get("package").is_some() || v.get("workspace").is_some() {
            f.stack.push(("Rust / Cargo".into(), "Cargo.toml".into()));
            let p = v.get("package");
            metadata_value(
                &mut f,
                p.and_then(|x| x.get("name")).and_then(toml::Value::as_str),
                p.and_then(|x| x.get("description"))
                    .and_then(toml::Value::as_str),
                "Cargo.toml",
            );
            f.license = p
                .and_then(|x| x.get("license"))
                .and_then(toml::Value::as_str)
                .and_then(|v| compact(v, 100));
            let lock = if path_file(root, "Cargo.lock") {
                " --locked"
            } else {
                ""
            };
            f.quick.push((
                format!("cargo build{lock}"),
                "Build Rust package/workspace".into(),
            ));
            f.quick
                .push((format!("cargo test{lock}"), "Run Cargo tests".into()));
        }
    }
    if let Some(v) = read(root, "package.json")
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(Value::is_object)
    {
        f.stack.push(("Node.js".into(), "package.json".into()));
        metadata_value(
            &mut f,
            v["name"].as_str(),
            v["description"].as_str(),
            "package.json",
        );
        if f.license.is_none() {
            f.license = v["license"].as_str().and_then(|v| compact(v, 100));
        }
        let explicit = v["packageManager"]
            .as_str()
            .and_then(|v| v.split_once('@').map(|(a, _)| a));
        let locks = [
            ("pnpm", "pnpm-lock.yaml", "pnpm install --frozen-lockfile"),
            ("yarn", "yarn.lock", "yarn install"),
            ("bun", "bun.lock", "bun install --frozen-lockfile"),
            ("bun", "bun.lockb", "bun install --frozen-lockfile"),
            ("npm", "package-lock.json", "npm ci"),
            ("npm", "npm-shrinkwrap.json", "npm ci"),
        ];
        let found: Vec<_> = locks
            .into_iter()
            .filter(|(pm, rel, _)| explicit.is_none_or(|p| p == *pm) && path_file(root, rel))
            .collect();
        let manager = explicit
            .filter(|p| matches!(*p, "npm" | "pnpm" | "yarn" | "bun"))
            .or_else(|| found.first().map(|v| v.0))
            .unwrap_or("npm");
        let conflicting = explicit.is_none() && found.iter().any(|v| v.0 != manager);
        let install = found
            .first()
            .map(|v| v.2.to_owned())
            .unwrap_or_else(|| format!("{manager} install"));
        if !conflicting {
            f.quick.push((
                install,
                "Install Node dependencies; review install scripts first".into(),
            ));
            if let Some(obj) = v["scripts"].as_object() {
                for (k, val) in obj {
                    if val.is_string()
                        && !k.starts_with('-')
                        && k.len() < 61
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
                    {
                        f.scripts.push(format!("{manager} run {k}"));
                    }
                }
                f.scripts.truncate(25);
            }
        } else {
            f.stack.push((
                "Multiple package-manager lockfiles; command not inferred".into(),
                "package.json".into(),
            ));
        }
    }
    if let Some(v) =
        read(root, "pyproject.toml").and_then(|s| toml::from_str::<toml::Value>(&s).ok())
    {
        f.stack.push(("Python".into(), "pyproject.toml".into()));
        if let Some(p) = v.get("project") {
            metadata_value(
                &mut f,
                p.get("name").and_then(toml::Value::as_str),
                p.get("description").and_then(toml::Value::as_str),
                "pyproject.toml",
            );
            if v.get("build-system").is_some() {
                f.quick.push((
                    "python -m pip install .".into(),
                    "Install the Python package".into(),
                ));
            }
        }
    }
    if path_file(root, "requirements.txt") {
        f.stack
            .push(("Python dependencies".into(), "requirements.txt".into()));
        f.quick.push((
            "python -m pip install -r requirements.txt".into(),
            "Install listed Python dependencies".into(),
        ));
    }
    if path_file(root, "go.mod") {
        f.stack.push(("Go modules".into(), "go.mod".into()));
        f.quick
            .push(("go test ./...".into(), "Run Go package tests".into()));
    }
    if let Some(txt) = read(root, "pom.xml") {
        if let Ok(doc) = roxmltree::Document::parse(&txt) {
            let p = doc.root_element();
            if p.tag_name().name() == "project" {
                let get = |key| {
                    p.children()
                        .find(|n| n.is_element() && n.tag_name().name() == key)
                        .and_then(|n| n.text())
                };
                metadata_value(&mut f, get("artifactId"), get("description"), "pom.xml");
                if path_file(root, "mvnw") {
                    f.quick.push((
                        "./mvnw test".into(),
                        "Run Maven wrapper tests (Unix shell)".into(),
                    ));
                } else if path_file(root, "mvnw.cmd") {
                    f.quick.push((
                        "mvnw.cmd test".into(),
                        "Run Maven wrapper tests (Windows Command Prompt)".into(),
                    ));
                }
            }
        }
    }
    if let Some(v) =
        read(root, "composer.json").and_then(|s| serde_json::from_str::<Value>(&s).ok())
    {
        metadata_value(
            &mut f,
            v["name"].as_str(),
            v["description"].as_str(),
            "composer.json",
        );
    }
    if (path_file(root, "build.gradle") || path_file(root, "build.gradle.kts"))
        && path_file(root, "gradlew")
    {
        f.quick.push((
            "./gradlew test".into(),
            "Run Gradle wrapper tests (Unix shell)".into(),
        ));
    }
    for (file, label) in [
        ("pom.xml", "Java / Maven"),
        ("build.gradle", "Gradle"),
        ("build.gradle.kts", "Gradle"),
        ("Gemfile", "Ruby / Bundler"),
        ("composer.json", "PHP / Composer"),
        ("Dockerfile", "Dockerfile"),
        ("Makefile", "Make"),
        ("CMakeLists.txt", "CMake"),
    ] {
        if path_file(root, file) {
            f.stack.push((label.into(), file.into()));
        }
    }
    if path_dir(root, ".github/workflows") {
        f.stack.push((
            "GitHub Actions workflow directory".into(),
            ".github/workflows".into(),
        ));
    }
    if let Some(v) = [".env.example", ".env.sample"]
        .into_iter()
        .find_map(|rel| read(root, rel))
    {
        f.env = parse_environment(&v);
    }
    f
}
fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn lang(n: &str) -> Option<&'static str> {
    Some(match extension(n).as_str() {
        "rs" => "Rust",
        "py" => "Python",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "c" | "h" => "C",
        "cpp" | "cc" | "hpp" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "html" => "HTML",
        "css" | "scss" => "CSS",
        "sh" | "bash" => "Shell",
        "ps1" => "PowerShell",
        "swift" => "Swift",
        "sql" => "SQL",
        "lua" => "Lua",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "zig" => "Zig",
        _ => return None,
    })
}
fn mermaid_label(s: &str) -> String {
    let p: String = s
        .chars()
        .take(50)
        .map(|c| {
            if c.is_alphanumeric() || "._/- ".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    if p.trim().is_empty() {
        "Item".into()
    } else {
        p
    }
}
fn diagram(out: &mut String, items: &[String]) {
    if items.is_empty() {
        return;
    }
    out.push_str("### Project map\n\nThis diagram shows files and folders found in the project, not runtime dependencies.\n\n```mermaid\nflowchart LR\n    R[\"Project root\"]\n");
    for (i, p) in items.iter().take(10).enumerate() {
        let _ = writeln!(out, "    R --> N{i}[\"{}\"]", mermaid_label(p));
    }
    out.push_str("```\n\n");
}
fn module_notes(out: &mut String, root: &Path, inventory: &Inventory) {
    let mut dirs = std::collections::BTreeSet::new();
    for file in &inventory.files {
        let Some((dir, name)) = file.rsplit_once('/') else {
            continue;
        };
        if dir.matches('/').count() < 3
            && matches!(
                name,
                "Cargo.toml"
                    | "package.json"
                    | "pyproject.toml"
                    | "requirements.txt"
                    | "go.mod"
                    | "pom.xml"
                    | "build.gradle"
                    | "build.gradle.kts"
                    | "composer.json"
                    | "CMakeLists.txt"
                    | "Gemfile"
            )
        {
            dirs.insert(dir);
        }
    }
    if dirs.is_empty() {
        return;
    }
    out.push_str("## Nested components\n\nDetected from nested build files. Run each command inside the component folder, not from the repository root. Commands were not executed.\n\n");
    for dir in dirs.iter().take(12) {
        let Some(path) = real(root, dir) else {
            continue;
        };
        let f = collect(&path);
        if f.stack.is_empty() {
            continue;
        }
        let _ = writeln!(
            out,
            "### {}\n\nWorking directory: {}.\n",
            md(dir),
            linked(dir)
        );
        if let Some((desc, src)) = f.purpose {
            let _ = writeln!(
                out,
                "{}\n\nSource: {}.\n",
                md(&desc),
                linked(&format!("{dir}/{src}"))
            );
        }
        for (tool, path) in f.stack {
            let _ = writeln!(out, "- {}: {}", md(&tool), linked(&format!("{dir}/{path}")));
        }
        if !f.quick.is_empty() || !f.scripts.is_empty() {
            out.push('\n');
            for (c, _) in f.quick {
                let _ = writeln!(out, "- `{c}`");
            }
            for c in f.scripts.iter().take(8) {
                let _ = writeln!(out, "- `{c}`");
            }
        }
        out.push('\n');
    }
    if dirs.len() > 12 {
        out.push_str("Additional components were omitted from the draft.\n\n");
    }
}
fn render_folder(root: &Path, visuals: bool) -> String {
    let fs = inventory(root);
    let mut f = collect(root);
    for name in fs
        .dirs
        .iter()
        .filter(|p| !p.contains('/') && p.ends_with(".xcodeproj"))
        .take(4)
    {
        let file = format!("{name}/project.pbxproj");
        if path_file(root, &file) {
            f.stack.push(("Xcode project".into(), name.clone()));
        }
    }
    let title = f
        .name
        .as_deref()
        .or(f.source_title.as_deref())
        .map(sanitized_name)
        .unwrap_or_else(|| sanitized_name(&name_part(root)));
    let mut out=format!("# {}\n\n> Generated by README Anything from local evidence. Review before publishing.\n\n## Overview\n\n",md(&title));
    if let Some((p, src)) = f.purpose {
        let _ = writeln!(out, "{}\n\nSource: {}.\n", md(&p), linked(&src));
    } else {
        out.push_str("Project purpose was not detected. Add a short description of what it does and who it is for.\n\n");
    }
    let _ = writeln!(
        out,
        "## At a glance\n\n- **Inventory:** {} files and {} folders in the scan.\n",
        fs.files.len(),
        fs.dirs.len()
    );
    if fs.truncated {
        out.push_str("- **Coverage:** partial inventory (scan limit: 4,096 entries or seven directory levels).\n");
    }
    if fs.unreadable > 0 {
        let _ = writeln!(
            out,
            "- **Coverage:** {} unreadable inventory entries.",
            fs.unreadable
        );
    }
    if !f.stack.is_empty() {
        out.push_str("\n| Detected tooling | Evidence |\n| --- | --- |\n");
        for (tool, path) in &f.stack {
            let _ = writeln!(out, "| {} | {} |", md(tool), linked(path));
        }
    } else {
        out.push_str(
            "- **Project tooling:** no recognized root manifest or tool file was detected.\n",
        );
    }
    out.push_str("\n## Getting started\n\n");
    if f.quick.is_empty() {
        out.push_str("Setup commands were not detected at the repository root. Check the nested components below if present, or document the first working run command here.\n\n");
    } else {
        out.push_str("Candidate commands based on manifests and lockfiles. The generator did not execute or verify them.\n\n");
        for (c, desc) in f.quick {
            let _ = write!(out, "**{}**\n\n```sh\n{c}\n```\n\n", md(&desc));
        }
    }
    if !f.scripts.is_empty() {
        out.push_str("### Scripts defined in package.json\n\n");
        for c in &f.scripts {
            let _ = writeln!(out, "- `{c}`");
        }
        out.push('\n');
    }
    module_notes(&mut out, root, &fs);
    if let Some(src) = f.source_doc.as_deref() {
        recover::imported(&mut out, src, &f.excerpts);
    }
    out.push_str("## Project structure\n\n");
    let mut items: Vec<_> = fs
        .dirs
        .iter()
        .filter(|p| !p.contains('/'))
        .take(14)
        .map(|p| format!("{p}/"))
        .collect();
    items.extend(
        f.stack
            .iter()
            .map(|(_, p)| p.clone())
            .filter(|p| !p.contains('/')),
    );
    for rel in [
        "src/main.rs",
        "src/lib.rs",
        "main.py",
        "app.py",
        "index.js",
        "src/index.ts",
        "src/index.js",
        "main.go",
        "manage.py",
        "index.html",
    ] {
        if path_file(root, rel) {
            items.push(rel.into());
        }
    }
    if items.is_empty() {
        items.extend(
            fs.files
                .iter()
                .filter(|p| !p.contains('/'))
                .take(12)
                .cloned(),
        );
    }
    items.sort();
    items.dedup();
    if visuals {
        diagram(&mut out, &items);
    }
    if items.is_empty() {
        out.push_str("No eligible files or directories were found.\n\n");
    } else {
        for p in items.iter().take(24) {
            let _ = writeln!(out, "- {}", linked(p));
        }
        out.push('\n');
    }
    let mut counts = BTreeMap::new();
    for path in &fs.files {
        if let Some(l) = lang(path) {
            *counts.entry(l).or_insert(0usize) += 1;
        }
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if visuals && !counts.is_empty() {
        out.push_str("### Source mix\n\nCounted by filename extension, not lines of code.\n\n| Type | Files | Relative count |\n| --- | ---: | --- |\n");
        for (l, n) in counts.iter().take(8) {
            let bars = (n * 12).div_ceil(counts[0].1);
            let _ = writeln!(out, "| {l} | {n} | {} |", "█".repeat(bars));
        }
        out.push('\n');
    }
    if visuals {
        let assets: Vec<_> = fs
            .files
            .iter()
            .filter(|p| {
                matches!(
                    extension(p).as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif"
                ) && (p.starts_with("docs/")
                    || p.starts_with("screenshots/")
                    || p.starts_with("images/")
                    || p.starts_with("image/")
                    || p.starts_with("assets/"))
            })
            .take(3)
            .collect();
        if !assets.is_empty() {
            out.push_str("## Existing visuals\n\n");
            for s in assets {
                let _ = writeln!(out, "![{}]({})\n", md(s), rel_href(s));
            }
        }
    }
    out.push_str("## Configuration\n\n");
    if f.env.is_empty() {
        out.push_str(
            "No variable names were detected from a checked example environment file.\n\n",
        );
    } else {
        out.push_str("Names from the example environment file; values were not copied.\n\n");
        for k in f.env {
            let _ = writeln!(out, "- `{k}`");
        }
        out.push('\n');
    }
    if !f.source_heads.is_empty() {
        out.push_str("## Topics in the existing notes\n\n");
        for h in f.source_heads {
            let _ = writeln!(out, "- {}", md(&h));
        }
        out.push('\n');
    }
    let licenses: Vec<_> = fs
        .files
        .iter()
        .filter(|p| {
            if p.contains('/') {
                return false;
            }
            let upper = p.to_ascii_uppercase();
            upper == "LICENSE"
                || upper == "LICENCE"
                || upper == "COPYING"
                || [
                    "LICENSE.", "LICENSE-", "LICENSE_", "LICENCE.", "LICENCE-", "COPYING-",
                ]
                .iter()
                .any(|prefix| upper.starts_with(prefix))
        })
        .take(10)
        .collect();
    out.push_str("## License and contributing\n\n");
    if let Some(name) = f.license.as_ref() {
        let _ = writeln!(out, "- Declared license: {}.", md(name));
    }
    for rel in &licenses {
        let _ = writeln!(out, "- License file: {}.", linked(rel));
    }
    if licenses.is_empty() && f.license.is_none() {
        out.push_str("- License not detected. Add or confirm it before redistribution.\n");
    }
    if let Some(rel) = ["CONTRIBUTING.md", "CONTRIBUTING"]
        .into_iter()
        .find(|p| path_file(root, p))
    {
        let _ = writeln!(out, "- Contribution guide: {}.", linked(rel));
    } else {
        out.push_str("- No contribution guide was detected.\n");
    }
    out.push_str(
        "\n---\n\nLocal scan only. Review all generated prose and links before sharing.\n",
    );
    out
}

fn render_file(path: &Path) -> io::Result<String> {
    let name = name_part(path);
    let ext = extension(&name);
    let size = fs::metadata(path)?.len();
    let mut out=format!("# {}\n\n## Input overview\n\n- **File:** {}\n- **Format:** {}\n- **Size:** {size} bytes\n\n",md(&sanitized_name(&name)),linked(&name),if ext.is_empty(){"not detected".into()}else{md(&ext)});
    if let Some(s) = matches!(
        ext.as_str(),
        "md" | "txt" | "rst" | "json" | "jsonl" | "csv" | "tsv"
    )
    .then(|| text(path))
    .flatten()
    {
        match ext.as_str() {
            "md" | "txt" | "rst" => {
                let (p, h) = notes(&s);
                if let Some(p) = p {
                    let _ = writeln!(out, "## Overview from the input\n\n{}\n", md(&p));
                }
                if !h.is_empty() {
                    out.push_str("## Topics\n\n");
                    for title in h {
                        let _ = writeln!(out, "- {}", md(&title));
                    }
                    out.push('\n');
                }
            }
            "csv" | "tsv" => {
                let delimiter = if ext == "tsv" { b'\t' } else { b',' };
                let mut r = csv::ReaderBuilder::new()
                    .delimiter(delimiter)
                    .from_reader(s.as_bytes());
                if let Ok(cols) = r.headers().cloned() {
                    if !cols.is_empty() {
                        let _ = writeln!(out, "## Data schema\n\n- **Columns:** {}", cols.len());
                        for col in cols.iter().take(40).filter_map(|s| compact(s, 90)) {
                            let _ = writeln!(out, "- {}", md(&col));
                        }
                        if cols.len() > 40 {
                            out.push_str("- More column names omitted.\n");
                        }
                        let mut n = 0;
                        let mut valid = true;
                        for row in r.records().take(10_001) {
                            if row.is_err() {
                                valid = false;
                                break;
                            }
                            n += 1;
                        }
                        if valid {
                            let _ = writeln!(
                                out,
                                "- **Data rows:** {}",
                                if n > 10_000 {
                                    "at least 10,000".into()
                                } else {
                                    n.to_string()
                                }
                            );
                        } else {
                            out.push_str(
                                "- Row count not reported: inconsistent or malformed rows.\n",
                            );
                        }
                        out.push('\n');
                    }
                }
            }
            "json" | "jsonl" => {
                let parsed = if ext == "jsonl" {
                    s.lines()
                        .find(|l| !l.trim().is_empty())
                        .and_then(|l| serde_json::from_str::<Value>(l).ok())
                } else {
                    serde_json::from_str::<Value>(&s).ok()
                };
                if let Some(v) = parsed {
                    out.push_str("## Data shape\n\n");
                    if ext == "jsonl" {
                        out.push_str("First non-empty record only.\n\n");
                    }
                    if let Some(rows) = v.as_array() {
                        let _ = writeln!(out, "- Array with {} items.", rows.len());
                    }
                    let obj = v.as_object().or_else(|| {
                        v.as_array()
                            .and_then(|a| a.first())
                            .and_then(Value::as_object)
                    });
                    if let Some(fields) = obj {
                        out.push_str("- Field names (first item for arrays):\n");
                        for n in fields.keys().take(40).filter_map(|s| compact(s, 90)) {
                            let _ = writeln!(out, "  - {}", md(&n));
                        }
                    } else if !v.is_array() {
                        let kind = match v {
                            Value::Null => "null",
                            Value::Bool(_) => "boolean",
                            Value::Number(_) => "number",
                            Value::String(_) => "string",
                            _ => "unknown",
                        };
                        let _ = writeln!(out, "- Scalar: {kind}.");
                    }
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    out.push_str("## Notes\n\nThis single-file scan reports available text headings, descriptions, or a supported data schema. Unrecognized formats are metadata-only; archives are not extracted. Review before publishing.\n");
    Ok(out)
}

pub fn generate(path: &Path, visuals: bool) -> io::Result<String> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input cannot be a symlink",
        ));
    }
    if meta.is_dir() {
        Ok(render_folder(path, visuals))
    } else if meta.is_file() && !risky(&name_part(path)) {
        render_file(path)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular folder or non-sensitive file",
        ))
    }
}
