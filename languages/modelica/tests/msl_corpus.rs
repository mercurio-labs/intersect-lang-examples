use intersect_lang_modelica::parse;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Modelica Standard Library 4.1.0, commit 8ae3d35c24e519cb2996cab20f3b13daf2b0c50a.
#[test]
#[ignore = "set MODELICA_MSL_410 to an extracted Modelica Standard Library 4.1.0 archive"]
fn parse_and_round_trip_msl_410() {
    let root = PathBuf::from(
        std::env::var_os("MODELICA_MSL_410").expect("MODELICA_MSL_410 is required for this test"),
    );
    assert!(
        root.join("Modelica/package.mo").is_file(),
        "expected the archive root"
    );

    let mut files = Vec::new();
    collect_sources(&root, &mut files).expect("enumerate corpus");
    files.sort();
    assert_eq!(files.len(), 2_671, "expected the exact MSL 4.1.0 corpus");

    let mut failures = Vec::new();
    for file in &files {
        let path = file.strip_prefix(&root).unwrap().to_string_lossy();
        let source = fs::read_to_string(file).expect("read corpus source");
        match parse(&path, &source) {
            Ok(document) => match document.to_modelica() {
                Ok(emitted) => match parse(&path, &emitted) {
                    Ok(reparsed) if document.root().structurally_eq(reparsed.root()) => {}
                    Ok(_) => failures.push(format!("{path}: emitted text changed the model graph")),
                    Err(error) => failures.push(format!("reimport: {error}")),
                },
                Err(error) => failures.push(format!("emit {path}: {error}")),
            },
            Err(error) => {
                let line = source[..error.span.start]
                    .bytes()
                    .filter(|byte| *byte == b'\n')
                    .count()
                    + 1;
                failures.push(format!("line {line}: {error}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} files failed:\n{}",
        failures.len(),
        files.len(),
        failures.join("\n")
    );
}

fn collect_sources(directory: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() && entry.file_name() != ".git" {
            collect_sources(&path, output)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "mo") {
            output.push(path);
        }
    }
    Ok(())
}
