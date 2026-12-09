use std::{
    env,
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, BufReader, BufWriter, Write},
    path::Path,
    process::ExitCode,
};

const USAGE: &str = "Usage: trace-lens <events.jsonl|-> [--format json|html|perfetto] [--out NEW_FILE] [--fail-on-findings]\nReads only the provided journal. Reports go to stdout unless --out is set.";

fn run(args: Vec<OsString>) -> Result<u8, String> {
    if args.first().is_some_and(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(0);
    }
    let input = args.first().ok_or_else(|| USAGE.to_string())?;
    if input != OsStr::new("-") && input.as_encoded_bytes().starts_with(b"-") {
        return Err(format!("missing or ambiguous input path\n{USAGE}"));
    }
    let mut format = None;
    let mut output = None;
    let mut fail = false;
    let mut tail = args.iter().skip(1);
    while let Some(flag) = tail.next() {
        match flag.to_str() {
            Some("--format") => {
                if format.is_some() {
                    return Err("duplicate --format".into());
                }
                let val = tail
                    .next()
                    .and_then(|s| s.to_str())
                    .ok_or("missing or invalid --format value")?;
                if !matches!(val, "json" | "html" | "perfetto") {
                    return Err("invalid --format; use json, html, or perfetto".into());
                }
                format = Some(val);
            }
            Some("--out") => {
                if output.is_some() {
                    return Err("duplicate --out".into());
                }
                let path = tail.next().ok_or("missing --out path")?;
                if path.is_empty() || path.as_encoded_bytes().starts_with(b"-") {
                    return Err("missing or ambiguous --out path; use an explicit path starting with ./ for a name beginning with -".into());
                }
                output = Some(path);
            }
            Some("--fail-on-findings") => {
                if fail {
                    return Err("duplicate --fail-on-findings".into());
                }
                fail = true;
            }
            _ => return Err(format!("unknown option\n{USAGE}")),
        }
    }
    let format = format.unwrap_or("json");
    let events = if input == "-" {
        trace_lens::parse(io::stdin().lock())?
    } else {
        if !fs::metadata(input)
            .map_err(|e| format!("cannot read input: {e}"))?
            .is_file()
        {
            return Err("input must be a regular file or stdin".into());
        }
        let file = File::open(input).map_err(|e| format!("cannot open input: {e}"))?;
        trace_lens::parse(BufReader::new(file))?
    };
    let report = trace_lens::analyze(events);
    fn write_report(
        mut out: impl Write,
        format: &str,
        report: &trace_lens::Report,
    ) -> io::Result<()> {
        match format {
            "json" => serde_json::to_writer_pretty(&mut out, report)?,
            "perfetto" => trace_lens::write_chrome_trace(report, &mut out)?,
            "html" => out.write_all(trace_lens::html(report).as_bytes())?,
            _ => unreachable!(),
        }
        out.write_all(b"\n")?;
        out.flush()
    }
    if let Some(path) = output {
        let file = File::options()
            .write(true)
            .create_new(true)
            .open(Path::new(path))
            .map_err(|e| format!("cannot create new output file: {e}"))?;
        write_report(BufWriter::new(file), format, &report)
            .map_err(|e| format!("cannot write output: {e}"))?;
    } else {
        write_report(BufWriter::new(io::stdout().lock()), format, &report)
            .map_err(|e| format!("cannot write stdout: {e}"))?;
    }
    Ok(if fail && !report.findings.is_empty() {
        3
    } else {
        0
    })
}

fn main() -> ExitCode {
    match run(env::args_os().skip(1).collect()) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("trace-lens: {e}");
            ExitCode::from(2)
        }
    }
}
