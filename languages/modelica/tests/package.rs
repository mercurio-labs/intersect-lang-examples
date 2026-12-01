use intersect_lang_modelica::{
    ANALYSIS_RESOURCE, BindingStatus, Document, analyze, compile_metamodel, from_intersect, parse,
    to_intersect, to_linked_intersect, write_modelica,
};
use intersect_model::{api::ModelEdit, storage::ModelRead};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixtures(group: &str) -> Vec<PathBuf> {
    fn collect(path: &Path, files: &mut Vec<PathBuf>) {
        if path.is_dir() {
            for entry in fs::read_dir(path).unwrap() {
                collect(&entry.unwrap().path(), files);
            }
        } else if path.extension().is_some_and(|ext| ext == "mo") {
            files.push(path.to_owned());
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(group);
    let mut files = Vec::new();
    collect(&root, &mut files);
    files.sort();
    assert!(!files.is_empty());
    files
}

fn parse_fixture(file: &Path) -> Document {
    let content = fs::read_to_string(file).unwrap();
    let resource = format!("file://{}", file.display());
    parse(&resource, &content).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn positive_fixtures_round_trip_through_the_rcore_graph() {
    let package = compile_metamodel().unwrap();
    let docs: Vec<_> = fixtures("positive")
        .iter()
        .map(|file| parse_fixture(file))
        .collect();
    let model = to_intersect(&package, &docs).unwrap();
    for document in &docs {
        let node = from_intersect(&model, document.resource()).unwrap();
        assert!(
            document.root().structurally_eq(&node),
            "{}",
            document.resource()
        );
        let text = write_modelica(&node)
            .unwrap_or_else(|error| panic!("{}: {error}", document.resource()));
        let reparsed = parse(document.resource(), &text).unwrap();
        assert!(
            document.root().structurally_eq(reparsed.root()),
            "{}",
            document.resource()
        );
    }
}

#[test]
fn cross_file_circuit_links_and_survives_archive_reload() {
    let docs: Vec<_> = fixtures("circuit")
        .iter()
        .map(|file| parse_fixture(file))
        .collect();
    let analysis = analyze(&docs);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    for (path, expected) in [
        (
            &["Device", "Resistor"][..],
            &["Bench", "Components", "Resistor"][..],
        ),
        (&["Pin"][..], &["Bench", "Interfaces", "Pin"][..]),
        (
            &["law", "voltage"][..],
            &["Bench", "Components", "PartialLaw", "voltage"][..],
        ),
    ] {
        assert!(analysis.bindings.iter().any(|binding| {
            binding.path == path
                && matches!(&binding.resolution, BindingStatus::Resolved(target) if target.path == expected)
        }), "{path:?} should link to {expected:?}");
    }
    let package = compile_metamodel().unwrap();
    let (model, _) = to_linked_intersect(&package, &docs).unwrap();
    let bytes = package.save(&model).unwrap();
    let (_, restored) = intersect_model::rcore::RcorePackage::reload(&bytes).unwrap();
    let view = restored.resource_view(ANALYSIS_RESOURCE).unwrap().unwrap();
    let analysis_root = restored.get(&view.roots()[0]).unwrap().unwrap();
    let stored = analysis_root.values["bindings"].as_array().unwrap();
    assert_eq!(stored.len(), analysis.bindings.len());
    let links: Vec<_> = stored
        .iter()
        .map(|id| restored.get(id.as_str().unwrap()).unwrap().unwrap())
        .collect();
    let resistor = links
        .iter()
        .find(|link| link.values["path"] == serde_json::json!(["Device", "Resistor"]))
        .unwrap();
    let from = restored
        .get(resistor.values["source"].as_str().unwrap())
        .unwrap()
        .unwrap();
    let to = restored
        .get(resistor.values["target"].as_str().unwrap())
        .unwrap()
        .unwrap();
    assert!(from.resource.ends_with("/Loop.mo"));
    assert!(to.resource.ends_with("/Components.mo"));
    for doc in &docs {
        let restored_node = from_intersect(&restored, doc.resource()).unwrap();
        assert!(doc.root().structurally_eq(&restored_node));
        assert_eq!(
            doc.to_modelica().unwrap(),
            write_modelica(&restored_node).unwrap()
        );
    }
}

#[test]
fn emits_an_edit_made_through_intersect_model() {
    let uri = "memory:editable.mo";
    let document = parse(uri, "model Original end Original;").unwrap();
    let package = compile_metamodel().unwrap();
    let mut model = to_intersect(&package, &[document]).unwrap();
    model
        .set_many(&[
            ("mo:0:1", "name", serde_json::json!("Renamed")),
            ("mo:0:2", "closingName", serde_json::json!("Renamed")),
        ])
        .unwrap();
    let edited = from_intersect(&model, uri).unwrap();
    assert_eq!(
        write_modelica(&edited).unwrap(),
        "model Renamed\nend Renamed;\n"
    );
}

#[test]
fn syntax_fixtures_fail_at_the_source() {
    for file in fixtures("negative/syntax") {
        let source = fs::read_to_string(&file).unwrap();
        let result = parse(&file.display().to_string(), &source);
        assert!(result.is_err(), "{} unexpectedly parsed", file.display());
        let error = result.unwrap_err();
        assert!(error.span.start <= error.span.end && error.span.end <= source.len());
    }
}

#[test]
fn validation_fixtures_have_the_expected_diagnostic() {
    for file in fixtures("negative/validation") {
        let name = file.file_stem().unwrap().to_str().unwrap();
        let code = match name {
            "DuplicateMember" => "duplicate-declaration",
            "MismatchedEnd" => "end-name",
            "UnknownClass" => "unresolved-name",
            "MisplacedBreak" => "break-context",
            "MisplacedReturn" => "return-context",
            "MisplacedEnd" => "end-subscript",
            "InvalidUnit" => "invalid-unit",
            _ => panic!("fixture has no expected diagnostic: {name}"),
        };
        let analysis = analyze(&[parse_fixture(&file)]);
        assert!(
            analysis
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "{name}: expected {code}, got {:?}",
            analysis.diagnostics
        );
    }
}

#[test]
fn import_and_class_extension_follow_source_scope() {
    let files = [
        parse(
            "memory:Library.mo",
            r#"
            package Library
              constant Real scale = 2;
              package Group
                constant Real width = 3;
              protected
                constant Real hidden = 4;
              end Group;
              model Base
                replaceable model Item
                  parameter Real gain = 1;
                end Item;
              end Base;
            end Library;
        "#,
        )
        .unwrap(),
        parse(
            "memory:Consumer.mo",
            r#"
            model Consumer
              import Scale = Library.scale;
              import Library.Group.*;
              extends Library.Base;
              redeclare model extends Item
                Real x = gain * Scale * width;
              end Item;
            end Consumer;
        "#,
        )
        .unwrap(),
    ];
    let analysis = analyze(&files);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    for (path, target) in [
        ("Scale", &["Library", "scale"][..]),
        ("width", &["Library", "Group", "width"][..]),
        ("gain", &["Library", "Base", "Item", "gain"][..]),
    ] {
        assert!(analysis.bindings.iter().any(|b| b.path == [path]
            && matches!(&b.resolution, BindingStatus::Resolved(d) if d.path == target)));
    }
}

#[test]
fn source_checks_reject_known_illegal_contexts() {
    let doc = parse(
        "memory:BadContexts.mo",
        r#"
        package P
          Real parameterless;
        protected
          model Hidden end Hidden;
        end P;
        model M
          P.Hidden member;
        end M;
        record R
        protected
          Real hidden;
        equation
          hidden = 1;
        end R;
        model Outside
          external "C";
        end Outside;
        encapsulated model Isolated
          M unqualified;
          .M qualified;
        end Isolated;
    "#,
    )
    .unwrap();
    let analysis = analyze(&[doc]);
    for code in [
        "package-component",
        "protected-access",
        "protected-section",
        "equation-section",
        "external-context",
        "unresolved-name",
    ] {
        assert!(
            analysis.diagnostics.iter().any(|diag| diag.code == code),
            "missing {code}: {:?}",
            analysis.diagnostics
        );
    }
    assert!(
        analysis.bindings.iter().any(|binding| binding.path == ["M"]
            && matches!(binding.resolution, BindingStatus::Resolved(_)))
    );
}

#[test]
fn short_alias_modifiers_and_expandable_connection_keep_their_context() {
    let document = parse(
        "memory:Bindings.mo",
        r#"
        package Bindings
          model Resistor
            parameter Real R = 1;
          end Resistor;
          expandable connector Bus
          end Bus;
          connector Pin
            Real potential;
            flow Real current;
          end Pin;
          model Use
            parameter Real R = 2;
            model Load = Resistor(R = R);
            Bus bus;
            Pin pin;
          equation
            connect(bus.signal, pin);
            assert(not terminal(), "terminal");
          end Use;
        end Bindings;
    "#,
    )
    .unwrap();
    let analysis = analyze(&[document]);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    for (path, expected) in [
        (&["R"][..], "enclosing"),
        (&["bus", "signal"][..], "deferred"),
        (&["terminal"][..], "builtin"),
    ] {
        assert!(
            analysis.bindings.iter().any(|binding| binding.path == path
                && match (&binding.resolution, expected) {
                    (BindingStatus::Resolved(declaration), "enclosing") =>
                        declaration.path == ["Bindings", "Use", "R"],
                    (BindingStatus::Deferred(_), "deferred")
                    | (BindingStatus::Builtin(_), "builtin") => true,
                    _ => false,
                }),
            "missing {expected} binding for {path:?}"
        );
    }
}
