//! The language folder as it ships: its starter project, read from where the
//! folder's build recipe says it is, analysed by this host.
use intersect_view_host::Host;
use serde_json::{Value, json};
use std::{fs, path::Path};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn the_starter_project_is_clean_and_has_its_views() -> Result {
    let definition = intersect_example_fmea::definition();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The folder is named by the language's id.
    let folder = repository.join("web/languages").join(&definition.id);
    let recipe: Value = serde_json::from_str(&fs::read_to_string(folder.join("build.json"))?)?;
    assert_eq!(recipe["host"], "languages/fmea");
    let mut sources = Vec::new();
    for path in recipe["starter"].as_array().ok_or("No starter")? {
        let path = repository.join(path.as_str().ok_or("Starter path is not text")?);
        let name = path.file_name().and_then(|name| name.to_str());
        sources.push(json!({
            "uri": name.ok_or("Starter file has no name")?,
            "text": fs::read_to_string(&path)?,
        }));
    }
    let mut host = Host::new(definition, Box::new(intersect_example_fmea::FmeaCommands))?;
    let analysis = host.dispatch(json!({
        "method": "workspace/analyze",
        "params": {"revision": 1, "sources": sources},
    }))?;
    assert_eq!(analysis["clean"], true, "{analysis}");
    let catalog = host.dispatch(json!({"method": "views/catalog", "params": {"revision": 1}}))?;
    let names: Vec<_> = catalog["views"]
        .as_array()
        .ok_or("No views")?
        .iter()
        .map(|view| view["name"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        names,
        ["Action register", "Failure worksheet", "Failure analysis"]
    );
    // The view a project opens with is one of them.
    let manifest: Value = serde_json::from_str(&fs::read_to_string(folder.join("language.json"))?)?;
    let opening = manifest["view"].as_str().ok_or("No opening view")?;
    assert!(
        catalog["views"]
            .as_array()
            .ok_or("No views")?
            .iter()
            .any(|view| view["key"] == opening)
    );
    // The starter's view files name nothing, so each view shows what the host
    // says it starts with: the analysis as a graph, and every row as a table.
    let mut shown = Vec::new();
    for key in ["structure", "failures", "actions"] {
        let scope = host.dispatch(json!({
            "method": "views/start",
            "params": {"revision": 1, "viewKey": key},
        }))?;
        let scene = host.dispatch(json!({
            "method": "views/scene",
            "params": {"revision": 1, "viewKey": key, "scope": scope},
        }))?;
        let scene = &scene["scene"];
        let drawn = scene["nodes"].as_array().or(scene["grid"]["rows"].as_array());
        shown.push(drawn.ok_or("Neither a graph nor a table")?.len());
    }
    assert_eq!(shown, [1, 2, 3]);
    Ok(())
}
