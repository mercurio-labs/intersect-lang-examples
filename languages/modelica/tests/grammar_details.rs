use intersect_lang_modelica::{Node, parse, parse_result_reference};

fn locate<'a>(node: &'a Node, kind: &str) -> Option<&'a Node> {
    if node.kind == kind {
        Some(node)
    } else {
        node.children_in_features()
            .find_map(|child| locate(child, kind))
    }
}

#[test]
fn result_references_have_a_dedicated_grammar() {
    let result = parse_result_reference("fixture", "der(.P.element[1], 2)").unwrap();
    assert_eq!(result.kind, "DerivativeResultReference");
    assert_eq!(result.get_text("order"), Some("2"));
    let component = result
        .get_child("target")
        .unwrap()
        .get_child("component")
        .unwrap();
    assert!(component.get_flag("absolute"));
    assert_eq!(component.get_children("segments").len(), 2);
    assert_eq!(
        parse_result_reference("fixture", "time").unwrap().kind,
        "TimeResultReference"
    );

    for spelling in ["der(time, 2.0)", "der(der(x), 2)", "x + y"] {
        assert!(
            parse_result_reference("fixture", spelling).is_err(),
            "{spelling}"
        );
    }
}

#[test]
fn preserves_unit_nodes_and_distinct_omitted_output_positions() {
    let source = "model T Real x = 40 /* separator */ 'cm'; algorithm (, x, ) := f(); end T;";
    let document = parse("fixture", source).unwrap();
    let literal = locate(document.root(), "IntegerLiteral").unwrap();
    assert_eq!(literal.get_text("spelling"), Some("40"));
    assert_eq!(literal.get_text("unit"), Some("'cm'"));
    let unit = literal.get_child("unitSyntax").unwrap();
    assert_eq!(&source[unit.span.start..unit.span.end], "cm");
    assert_eq!(
        unit.get_child("numerator").unwrap().get_children("factors")[0].get_text("symbol"),
        Some("cm")
    );
    let outputs = locate(document.root(), "OutputExpressionList").unwrap();
    let slots = outputs.get_children("slots");
    assert_eq!(slots.len(), 3);
    assert!(slots[0].get_child("value").is_none());
    assert!(slots[1].get_child("value").is_some());
    assert!(slots[2].get_child("value").is_none());
}
