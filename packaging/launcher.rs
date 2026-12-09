use std::{
    env, ffi::OsString, fs::{self, OpenOptions}, io::{self, Write},
    path::{Path, PathBuf}, process::{Command, ExitCode, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const TOOL: &str = env!("LAUNCH_TOOL");

fn prompt(msg: &str) -> io::Result<String> {
    print!("{msg}");
    io::stdout().flush()?;
    let mut s = String::new();
    io::stdin().read_line(&mut s)?;
    Ok(s.trim().to_owned())
}
fn unique(dir: &Path, prefix: &str, ext: &str) -> io::Result<PathBuf> {
    let dir = dir.join("Output");
    fs::create_dir_all(&dir)?;
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    Ok(dir.join(format!("{prefix}-{t}-{}.{ext}",std::process::id())))
}
fn supplied_input(dropped: Option<OsString>, dir: &Path, sample: &str, demo: bool) -> io::Result<PathBuf> {
    if let Some(path)=dropped { return Ok(PathBuf::from(path)); }
    if demo { return Ok(dir.join("Sample").join(sample)); }
    let name=prompt("Paste or drag the input path here, or press Enter for the sample: ")?;
    if name.is_empty() { return Ok(dir.join("Sample").join(sample)); }
    let cleaned=name.strip_prefix('"').and_then(|s|s.strip_suffix('"')).unwrap_or(&name);
    fs::canonicalize(cleaned)
}
fn launch(dir:&Path,demo:bool,drop_arg:Option<OsString>)->Result<u8,String>{
    let (title,sample)=match TOOL{
        "wear-reducer"=>("Wear Reducer","readings.json"),
        "trace-lens"=>("Trace Lens","journal.jsonl"),
        "readme-doctor"=>("README Doctor","project"),
        "readme-anything"=>("README Anything","project"),
        _=>unreachable!(),
    };
    println!("\n{title} | Windows x64\n");
    let input=supplied_input(drop_arg,dir,sample,demo).map_err(|e|format!("Could not open that input path: {e}"))?;
    println!("Input: {}",input.display());
    let exe=dir.join(format!("{TOOL}.exe"));
    if !exe.is_file(){ return Err(format!("{TOOL}.exe is missing. Extract the whole folder before opening Run.exe.")); }
    let mut command=Command::new(exe);
    let mut output=None;
    let mut owns_output=false;
    match TOOL {
        "wear-reducer"=>{
            let s=if demo {String::new()}else{prompt("Strategy [max/min/avg], default max: ").map_err(|e|e.to_string())?};
            let strategy=if s.is_empty(){"max"}else{s.as_str()};
            if !matches!(strategy,"max"|"min"|"avg"){return Err("Choose max, min, or avg.".into());}
            let f=if demo{String::new()}else{prompt("Rows per bucket, default 2: ").map_err(|e|e.to_string())?};
            let factor=if f.is_empty(){2}else{f.parse::<u64>().ok().filter(|n|*n>=1 && *n<=i64::MAX as u64).ok_or("Enter a positive whole number rows-per-bucket.")?};
            command.arg(strategy).arg(factor.to_string()).arg(&input);
            let path=unique(dir,"reduced","json").map_err(|e|e.to_string())?;
            let file=OpenOptions::new().create_new(true).write(true).open(&path).map_err(|e|e.to_string())?;
            command.stdout(Stdio::from(file));
            output=Some(path);
            owns_output=true;
        }
        "trace-lens"=>{
            let path=unique(dir,"trace-report","html").map_err(|e|e.to_string())?;
            command.arg(&input).args(["--format","html","--out"]).arg(&path);
            output=Some(path);
        }
        "readme-doctor"=>{command.arg(&input);}
        "readme-anything"=>{
            let save=if demo{false}else{matches!(prompt("Create README.generated.md next to the input? [y/N]: ").map_err(|e|e.to_string())?.to_ascii_lowercase().as_str(),"y"|"yes")};
            command.arg(&input);
            if save {command.arg("--write");}
        }
        _=>unreachable!(),
    }
    let status=command.status().map_err(|e|{if owns_output{if let Some(p)=&output{let _=fs::remove_file(p);}}format!("Could not start {title}: {e}")})?;
    let code=status.code().and_then(|c|u8::try_from(c).ok()).unwrap_or(2);
    if code==0 {
        if let Some(path)=output {println!("Saved: {}",path.display());}
    } else if TOOL=="readme-doctor" && code==1 {
        println!("Scan completed. Findings are listed above.");
    } else {
        if owns_output {if let Some(p)=output {let _=fs::remove_file(p);}}
        eprintln!("{title} stopped with exit code {code}. Check the error above.");
    }
    Ok(code)
}
fn main()->ExitCode{
    let mut args=env::args_os().skip(1);
    let arg=args.next();
    let demo=arg.as_ref().is_some_and(|p|p=="--demo");
    let dir=env::current_exe().ok().and_then(|p|p.parent().map(Path::to_owned));
    let result=match dir{
        Some(path)=>launch(&path,demo,if demo{None}else{arg}),
        None=>Err("Cannot locate the launcher folder.".into()),
    };
    let code=match result{Ok(c)=>c,Err(e)=>{eprintln!("{e}");2}};
    if !demo {let _=prompt("\nPress Enter to close...");}
    ExitCode::from(code)
}
