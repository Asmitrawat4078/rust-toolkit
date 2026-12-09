use readme_doctor::{bounded_text, document, inspect, Config};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "Usage: readme-doctor [REPO] [--doc README.md] [--format text|json|github] [--config .readme-doctor.json]\nLint supported examples and paths without executing commands. Exit 1 means findings; exit 2 means usage or I/O error.";

fn run() -> Result<u8, String> {
    let mut args = env::args_os().skip(1);
    let mut root = None;
    let (mut doc, mut fmt, mut config) = (None, None, None);
    while let Some(v) = args.next() {
        match v.to_str() {
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(0);
            }
            Some("--doc" | "--format" | "--config") => {
                let f = v.to_str().unwrap();
                let next = args
                    .next()
                    .and_then(|a| a.into_string().ok())
                    .filter(|a| !a.starts_with('-'))
                    .ok_or_else(|| format!("missing value for {f}"))?;
                let slot = match f {
                    "--doc" => &mut doc,
                    "--format" => &mut fmt,
                    _ => &mut config,
                };
                if slot.replace(next).is_some() {
                    return Err(format!("duplicate {f}"));
                }
            }
            _ if v.as_encoded_bytes().starts_with(b"-") => return Err("unrecognized option".into()),
            _ => {
                if root.replace(PathBuf::from(v)).is_some() {
                    return Err("one repository at a time".into());
                }
            }
        }
    }
    let root = fs::canonicalize(root.as_deref().unwrap_or_else(|| Path::new(".")))
        .map_err(|e| format!("could not open repository: {e}"))?;
    if !root.is_dir() {
        return Err("repository must be a directory".into());
    }
    let fmt = fmt.as_deref().unwrap_or("text");
    if !matches!(fmt, "text" | "json" | "github") {
        return Err("format must be text, json, or github".into());
    }
    let doc = doc.unwrap_or_else(|| "README.md".into());
    let cfg = if let Some(config) = config {
        let p = document(&root, &config)?;
        let value = bounded_text(&p).map_err(|e| format!("cannot read config: {e}"))?;
        serde_json::from_str(&value).map_err(|e| format!("invalid config: {e}"))?
    } else {
        Config::default()
    };
    let path = document(&root, &doc)?;
    let report = inspect(&root, &path, doc, &cfg)?;
    let mut out = io::stdout().lock();
    let printable = |s: &str| {
        s.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
    };
    let github = |s: &str, property| {
        let s = s
            .replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        if property {
            s.replace(',', "%2C").replace(':', "%3A")
        } else {
            s
        }
    };
    let result = (|| -> io::Result<()> {
        match fmt {
            "json" => {
                serde_json::to_writer_pretty(&mut out, &report)?;
                writeln!(out)?;
            }
            "github" => {
                for f in &report.findings {
                    writeln!(
                        out,
                        "::error file={},line={},title={}::{}",
                        github(&printable(&report.doc), true),
                        f.line,
                        f.code,
                        github(&printable(&f.message), false)
                    )?;
                }
            }
            _ => {
                for f in &report.findings {
                    writeln!(
                        out,
                        "{}:{} [{}] {}",
                        printable(&report.doc),
                        f.line,
                        f.code,
                        printable(&f.message)
                    )?;
                }
                writeln!(
                    out,
                    "{} supported checks, {} findings (no commands executed).",
                    report.checks,
                    report.findings.len()
                )?;
            }
        }
        Ok(())
    })();
    result.map_err(|e| format!("could not write report: {e}"))?;
    Ok(u8::from(!report.findings.is_empty()))
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("readme-doctor: {e}");
            ExitCode::from(2)
        }
    }
}
