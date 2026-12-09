use percent_encoding::percent_decode_str;
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

const MAX_TEXT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub line: usize,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub commands: BTreeMap<String, Contract>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub subcommands: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub doc: String,
    pub checks: usize,
    pub findings: Vec<Finding>,
}

pub fn bounded_text(path: &Path) -> io::Result<String> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    let mut buf = Vec::new();
    File::open(path)?.take(MAX_TEXT + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_TEXT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "text file exceeds 2 MiB",
        ));
    }
    String::from_utf8(buf)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "expected UTF-8 text"))
}

#[derive(Debug)]
enum Local {
    Found(PathBuf),
    Missing,
    Outside,
}

fn resolve(root: &Path, start: &Path, rel: &str) -> Local {
    if rel.contains('\\') || rel.contains(':') || rel.starts_with('/') {
        return Local::Outside;
    }
    let mut cursor = start.to_path_buf();
    for piece in Path::new(rel).components() {
        match piece {
            Component::CurDir => {}
            Component::ParentDir => {
                if cursor == root || !cursor.pop() {
                    return Local::Outside;
                }
            }
            Component::Normal(p) => match fs::canonicalize(cursor.join(p)) {
                Ok(path) if path.starts_with(root) => cursor = path,
                Ok(_) => return Local::Outside,
                Err(_) => return Local::Missing,
            },
            _ => return Local::Outside,
        }
    }
    Local::Found(cursor)
}

fn manifest_from(root: &Path, cwd: &Path, file: &str) -> Local {
    for base in cwd.ancestors().take_while(|p| p.starts_with(root)) {
        match resolve(root, base, file) {
            Local::Missing => {}
            result => return result,
        }
    }
    Local::Missing
}

pub fn document(root: &Path, rel: &str) -> Result<PathBuf, String> {
    match resolve(root, root, rel) {
        Local::Found(p) if p.is_file() => Ok(p),
        _ => Err("document must be an existing file inside the repository".into()),
    }
}

struct Audit<'a> {
    root: &'a Path,
    config: &'a Config,
    report: Report,
}

impl Audit<'_> {
    fn flag(&mut self, line: usize, code: &'static str, message: String) {
        self.report.findings.push(Finding {
            line,
            code,
            message,
        });
    }

    fn check_command(&mut self, cwd: &Path, w: &[String], line: usize) {
        let cmd = w[0].as_str();
        let arg = |i: usize| w.get(i).map(String::as_str);
        let invocation = match cmd {
            "npx" => arg(1).filter(|v| !v.starts_with('-')).map(|s| (s, 2)),
            _ => Some((cmd, 1)),
        };
        if let Some((name, index)) = invocation {
            if let Some(rule) = self.config.commands.get(name) {
                self.report.checks += 1;
                if !matches!(arg(index), Some("--help" | "--version" | "-h" | "-V"))
                    && !arg(index).is_some_and(|v| rule.subcommands.iter().any(|s| s == v))
                {
                    let expected = rule.subcommands.join(" | ");
                    self.flag(
                        line,
                        "missing_subcommand",
                        format!("'{name}' expects a subcommand: {expected}"),
                    );
                }
            }
        }
        if matches!(cmd, "npm" | "pnpm" | "yarn" | "bun") && arg(1) == Some("run") {
            let Some(script) = arg(2).filter(|s| !s.starts_with('-')) else {
                return;
            };
            self.report.checks += 1;
            let manifest = match manifest_from(self.root, cwd, "package.json") {
                Local::Found(path) => path,
                _ => {
                    self.flag(
                        line,
                        "missing_package_json",
                        "No readable package.json in this directory or its repository ancestors."
                            .into(),
                    );
                    return;
                }
            };
            match bounded_text(&manifest)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .filter(Value::is_object)
            {
                Some(v) if v["scripts"][script].is_string() => {}
                Some(v) => {
                    let keys = v["scripts"]
                        .as_object()
                        .map(|o| o.keys().cloned().collect::<Vec<_>>().join(", "))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "none".into());
                    self.flag(
                        line,
                        "missing_package_script",
                        format!(
                            "'{script}' is not defined in package.json scripts. Available: {keys}."
                        ),
                    );
                }
                None => self.flag(
                    line,
                    "invalid_package_json",
                    "Could not parse package.json.".into(),
                ),
            }
            return;
        }
        if cmd == "cargo" && arg(1) == Some("run") {
            let cargo_args: Vec<&str> = w
                .iter()
                .skip(2)
                .map(String::as_str)
                .take_while(|s| *s != "--")
                .collect();
            if cargo_args.iter().any(|s| {
                matches!(
                    *s,
                    "-p" | "--package" | "--manifest-path" | "--workspace" | "--example"
                ) || s.starts_with("-p=")
                    || s.starts_with("--package=")
                    || s.starts_with("--manifest-path=")
                    || s.starts_with("--example=")
            }) || cargo_args
                .iter()
                .any(|s| s.starts_with("-p") && !s.starts_with("--"))
            {
                return;
            }
            let bin = cargo_args
                .windows(2)
                .find(|a| a[0] == "--bin")
                .map(|a| a[1])
                .or_else(|| cargo_args.iter().find_map(|s| s.strip_prefix("--bin=")));
            if let Some(bin) = bin.filter(|b| !b.starts_with('-') && !b.is_empty()) {
                self.cargo_bin(cwd, line, bin);
            }
            return;
        }
        let Some(path) = arg(1).filter(|s| !s.starts_with('-')) else {
            return;
        };
        let lower = path.to_ascii_lowercase();
        let supported = match cmd {
            "python" | "python3" => lower.ends_with(".py"),
            "node" => [".js", ".mjs", ".cjs"].iter().any(|x| lower.ends_with(x)),
            "bash" | "sh" => lower.ends_with(".sh"),
            _ => false,
        };
        if supported
            && !path
                .split('/')
                .any(|p| matches!(p, "target" | "dist" | "build" | "node_modules" | ".venv"))
        {
            match resolve(self.root, cwd, path) {
                Local::Outside => {}
                Local::Found(p) if p.is_file() => self.report.checks += 1,
                _ => {
                    self.report.checks += 1;
                    self.flag(
                        line,
                        "missing_script_file",
                        format!("Script file '{path}' does not exist in this command's directory."),
                    );
                }
            }
        }
    }

    fn cargo_bin(&mut self, cwd: &Path, line: usize, name: &str) {
        self.report.checks += 1;
        let Local::Found(path) = manifest_from(self.root, cwd, "Cargo.toml") else {
            self.flag(
                line,
                "missing_cargo_manifest",
                "No readable Cargo.toml in this directory or its repository ancestors.".into(),
            );
            return;
        };
        let Some(v) = bounded_text(&path)
            .ok()
            .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        else {
            self.flag(
                line,
                "invalid_cargo_manifest",
                "Could not parse Cargo.toml.".into(),
            );
            return;
        };
        // A virtual workspace can supply binaries through its members, which v1 does not resolve.
        if v.get("workspace").is_some() {
            self.report.checks -= 1;
            return;
        }
        let declared = v
            .get("bin")
            .and_then(toml::Value::as_array)
            .is_some_and(|a| {
                a.iter()
                    .any(|b| b.get("name").and_then(toml::Value::as_str) == Some(name))
            });
        let package = v.get("package");
        let autodiscover = package
            .and_then(|p| p.get("autobins"))
            .and_then(toml::Value::as_bool)
            != Some(false);
        let package_name = package
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str);
        let base = path.parent().unwrap_or(cwd);
        let actual =
            |rel: &str| matches!(resolve(self.root,base,rel),Local::Found(p) if p.is_file());
        let inferred = autodiscover
            && ((package_name == Some(name) && actual("src/main.rs"))
                || actual(&format!("src/bin/{name}.rs"))
                || actual(&format!("src/bin/{name}/main.rs")));
        if !declared && !inferred {
            self.flag(
                line,
                "missing_cargo_binary",
                format!("Cargo binary '{name}' is not declared or discoverable."),
            );
        }
    }

    fn commands(&mut self, s: &str, line: usize, cwd: &mut Option<PathBuf>) {
        let mut s = s.trim();
        if let Some(rest) = s.strip_prefix("$ ") {
            s = rest;
        }
        if s.is_empty() || s.starts_with('#') {
            return;
        }
        if s.ends_with('\\') {
            if s.starts_with("cd ") {
                *cwd = None;
            }
            return;
        }
        let Some(chains) = chain_parts(s) else {
            // Avoid assuming a directory after unmodelled conditional shell code.
            *cwd = None;
            return;
        };
        for command in chains {
            let Ok(w) = shell_words::split(command) else {
                continue;
            };
            if w.is_empty() {
                continue;
            }
            if w[0] == "cd" {
                *cwd = match (
                    cwd.as_deref(),
                    w.get(1).filter(|p| !p.starts_with(['-', '~'])),
                ) {
                    (Some(base), Some(p)) if w.len() == 2 => match resolve(self.root, base, p) {
                        Local::Found(r) if r.is_dir() => Some(r),
                        _ => {
                            self.report.checks += 1;
                            self.flag(
                                line,
                                "missing_directory",
                                format!("Directory '{p}' does not exist inside the repository."),
                            );
                            None
                        }
                    },
                    _ => None,
                };
            } else if matches!(
                w[0].as_str(),
                "pushd"
                    | "popd"
                    | "source"
                    | "."
                    | "eval"
                    | "if"
                    | "then"
                    | "else"
                    | "fi"
                    | "for"
                    | "while"
                    | "case"
                    | "function"
            ) {
                *cwd = None;
            } else if let Some(cwd) = cwd.as_deref() {
                self.check_command(cwd, &w, line);
            }
        }
    }

    fn link(&mut self, base: &Path, dest: &str, line: usize) {
        if dest.starts_with(['#', '/', '~'])
            || dest
                .split(['#', '?'])
                .next()
                .is_some_and(|s| s.contains(':'))
        {
            return;
        }
        let Some(path) = dest.split(['#', '?']).next().filter(|p| !p.is_empty()) else {
            return;
        };
        let Ok(path) = percent_decode_str(path).decode_utf8() else {
            return;
        };
        match resolve(self.root, base, &path) {
            Local::Outside => {}
            Local::Found(_) => self.report.checks += 1,
            Local::Missing => {
                self.report.checks += 1;
                self.flag(
                    line,
                    "broken_local_link",
                    format!("Local link target '{path}' does not exist."),
                );
            }
        }
    }
}

// Small literal-command subset: quoting and comments, plus top-level &&.
// Substitutions, pipes, redirects and control commands are not evaluated.
fn chain_parts(s: &str) -> Option<Vec<&str>> {
    let mut quote = 0;
    let mut escaped = false;
    let mut start = 0;
    let mut words = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if b == b'\\' && quote != b'\'' {
            escaped = true;
            i += 1;
            continue;
        }
        if b == quote {
            quote = 0;
            i += 1;
            continue;
        }
        if b == b'$' || b == b'`' {
            return None;
        }
        if quote == 0 {
            if b == b'\'' || b == b'"' {
                quote = b;
            } else if b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
                break;
            } else if b == b'&' && bytes.get(i + 1) == Some(&b'&') {
                words.push(&s[start..i]);
                i += 1;
                start = i + 1;
            } else if b";|<>*&".contains(&b) {
                return None;
            }
        }
        i += 1;
    }
    if quote != 0 || escaped {
        return None;
    }
    words.push(&s[start..i]);
    Some(words)
}

pub fn inspect(
    root: &Path,
    doc: &Path,
    relative: String,
    config: &Config,
) -> Result<Report, String> {
    // Normalize Windows line endings before parsing: pulldown-cmark can emit
    // separate text events for CRLF inside fenced blocks.
    let md = bounded_text(doc)
        .map_err(|e| format!("cannot read Markdown: {e}"))?
        .replace("\r\n", "\n");
    let starts: Vec<_> = std::iter::once(0)
        .chain(md.match_indices('\n').map(|(n, _)| n + 1))
        .collect();
    let line_at = |n| starts.partition_point(|s| *s <= n);
    let mut audit = Audit {
        root,
        config,
        report: Report {
            doc: relative,
            checks: 0,
            findings: vec![],
        },
    };
    let mut cwd = Some(root.to_path_buf());
    let mut continued = false;
    let mut block = "";
    let mut base_line = 1;
    let base = doc.parent().unwrap_or(root);
    for (event, range) in Parser::new(&md).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang))) => {
                block = match lang.split_whitespace().next().unwrap_or("") {
                    "sh" | "bash" | "shell" | "zsh" => "shell",
                    "yaml" | "yml" => "yaml",
                    _ => "",
                };
                cwd = Some(root.to_path_buf());
                continued = false;
                base_line = line_at(range.start) + 1;
            }
            Event::End(TagEnd::CodeBlock) => block = "",
            Event::Text(t) if !block.is_empty() => {
                let first = base_line.max(line_at(range.start));
                for (offset, row) in t.lines().enumerate() {
                    if block == "yaml" {
                        let Some(cmd) = row.trim().strip_prefix("run:").map(str::trim) else {
                            continue;
                        };
                        if cmd.is_empty() || cmd.starts_with(['>', '|', '"', '\'']) {
                            continue;
                        }
                        let mut local = Some(root.to_path_buf());
                        audit.commands(cmd, first + offset, &mut local);
                        continue;
                    }
                    if continued {
                        continued = row.trim_end().ends_with('\\');
                        continue;
                    }
                    continued = row.trim_end().ends_with('\\');
                    audit.commands(row, first + offset, &mut cwd);
                }
                base_line = first + t.lines().count();
            }
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                audit.link(base, &dest_url, line_at(range.start))
            }
            _ => {}
        }
    }
    audit.report.findings.sort_by_key(|e| e.line);
    Ok(audit.report)
}
