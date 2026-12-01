use intersect_lang_modelica::{Document, compile_metamodel, parse, to_linked_intersect};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next().and_then(|arg| arg.into_string().ok());
    let paths: Vec<_> = args.map(PathBuf::from).collect();
    match (command.as_deref(), paths.as_slice()) {
        (Some("schema"), []) => {
            compile_metamodel()?;
            print!("{}", intersect_lang_modelica::METAMODEL);
        }
        (Some("parse"), [path]) => {
            let document = load(path)?;
            println!("{}", serde_json::to_string_pretty(document.root())?);
        }
        (Some("emit"), [path]) => print!("{}", load(path)?.to_modelica()?),
        (Some("check" | "model" | "roundtrip"), [_, ..]) => {
            let mut files = Vec::new();
            for path in &paths {
                collect(path, &mut files)?;
            }
            files.sort();
            files.dedup();
            if files.is_empty() {
                return Err("no .mo files found".into());
            }
            if command.as_deref() == Some("roundtrip") {
                for file in &files {
                    load(file)?.to_modelica().map_err(|error| {
                        format!("{}: {error}", file.display())
                    })?;
                }
                println!("Round-tripped {} Modelica files", files.len());
                return Ok(());
            }
            let documents = files.iter().map(|file| load(file)).collect::<Result<Vec<_>, _>>()?;
            let package = compile_metamodel()?;
            let (model, result) = to_linked_intersect(&package, &documents)?;
            if command.as_deref() == Some("check") {
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            if !result.diagnostics.is_empty() {
                if command.as_deref() == Some("model") {
                    for diagnostic in &result.diagnostics {
                        eprintln!("{diagnostic}");
                    }
                }
                return Err(format!("{} Modelica diagnostics", result.diagnostics.len()).into());
            }
            if command.as_deref() == Some("model") {
                io::stdout().lock().write_all(&package.save(&model)?)?;
            }
        }
        _ => return Err("Usage: intersect-lang-modelica schema | parse FILE.mo | emit FILE.mo | check PATH... | model PATH... | roundtrip PATH...".into()),
    }
    Ok(())
}

fn load(path: &Path) -> Result<Document, Box<dyn Error>> {
    let path = path.canonicalize()?;
    let source = fs::read_to_string(&path)?;
    let mut resource = "file://".to_owned();
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            resource.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(&mut resource, "%{byte:02X}")?;
        }
    }
    Ok(parse(&resource, &source)?)
}

fn collect(path: &Path, result: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if !entry.file_type()?.is_symlink() {
                collect(&entry.path(), result)?;
            }
        }
    } else if path.extension().is_some_and(|ext| ext == "mo") {
        result.push(path.canonicalize()?);
    }
    Ok(())
}
