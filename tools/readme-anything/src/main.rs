use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
const USAGE:&str="README Anything\nUsage: readme-anything [FOLDER|FILE] [--write] [--no-visuals]\nDefault prints Markdown. --write creates README.generated.md next to the input (never overwrites).";
fn run() -> Result<(), String> {
    let (mut root, mut save, mut visuals) = (None, false, true);
    let mut positional = false;
    for arg in env::args_os().skip(1) {
        match arg.to_str().filter(|_| !positional) {
            Some("--") => positional = true,
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--version" | "-V") => {
                println!("readme-anything {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some("--write") => save = true,
            Some("--no-visuals") => visuals = false,
            _ if !positional && arg.as_encoded_bytes().starts_with(b"-") => {
                return Err(USAGE.into())
            }
            _ => {
                if root.replace(PathBuf::from(arg)).is_some() {
                    return Err("accepts one input at a time".into());
                }
            }
        }
    }
    let input = root.unwrap_or_else(|| PathBuf::from("."));
    // Check the input before canonicalizing so a symlink is not made indistinguishable from a file.
    let typ = fs::symlink_metadata(&input)
        .map_err(|e| format!("cannot open input: {e}"))?
        .file_type();
    if typ.is_symlink() {
        return Err("input cannot be a symlink".into());
    }
    let input = fs::canonicalize(input).map_err(|e| format!("cannot open input: {e}"))?;
    let doc = readme_anything::generate(&input, visuals)
        .map_err(|e| format!("could not generate README: {e}"))?;
    if save {
        let target = if input.is_dir() {
            input.as_path()
        } else {
            input.parent().unwrap_or_else(|| Path::new("."))
        }
        .join("README.generated.md");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| {
                format!("could not create README.generated.md (existing files are protected): {e}")
            })?;
        file.write_all(doc.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| format!("could not write output: {e}"))?;
        eprintln!("Created {}", target.display());
    } else {
        io::stdout()
            .lock()
            .write_all(doc.as_bytes())
            .map_err(|e| format!("could not write output: {e}"))?;
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("readme-anything: {e}");
            ExitCode::from(2)
        }
    }
}
