use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    process::ExitCode,
};

const USAGE: &str = "Usage: wear-reducer <min|max|avg> <factor> [records.json|-]\nJSON input: [[timestamp,power,\"channel\"], ...]. Default: stdin.";
const MAX_BYTES: u64 = 16 * 1024 * 1024;
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args
        .first()
        .is_some_and(|a| matches!(a.to_str(), Some("--help" | "-h")))
    {
        println!("{USAGE}");
        return Ok(());
    }
    if !(2..=3).contains(&args.len()) {
        return Err(USAGE.into());
    }
    let factor: i64 = args[1]
        .to_str()
        .ok_or("factor must be an integer")?
        .parse()
        .map_err(|_| "factor must be an integer")?;
    let mut data = Vec::new();
    match args.get(2).map(|a| a.as_os_str()) {
        None => io::stdin()
            .lock()
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data),
        Some(path) if path == OsStr::new("-") => io::stdin()
            .lock()
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data),
        Some(path) => File::open(path)
            .map_err(|e| format!("cannot open input: {e}"))?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data),
    }
    .map_err(|e| format!("cannot read input: {e}"))?;
    if data.len() as u64 > MAX_BYTES {
        return Err("input exceeds 16 MiB".into());
    }
    let rows: Vec<serde_json::Value> =
        serde_json::from_slice(&data).map_err(|_| "expected a JSON array of records")?;
    let result = wear_reducer::reduce(&rows, args[0].to_str().ok_or("invalid strategy")?, factor)?;
    println!(
        "{}",
        serde_json::to_string(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wear-reducer: {e}");
            ExitCode::from(2)
        }
    }
}
