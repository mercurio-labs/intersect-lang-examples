use super::Writer;
use crate::Node;

pub(super) fn render(node: &Node, out: &mut Writer) -> bool {
    match node.kind.as_str() {
        "StoredDefinition" => {
            if let Some(within) = node.get_child("within") {
                terminated(out, within);
            }
            for class in node.get_children("classes") {
                terminated(out, class);
            }
        }
        "WithinClause" => {
            out.text("within");
            spaced_child(out, node, "name");
        }
        "Name" => out.text(&node.get_texts("segments").join(".")),
        "TypeSpecifier" => {
            if node.get_flag("absolute") {
                out.text(".");
            }
            out.child(node, "name");
        }
        "ClassDefinition" => class_definition(out, node),
        "LongClassSpecifier" | "ExtendedClassSpecifier" => long_class(out, node),
        "ShortClassSpecifier" => {
            out.text(" = ");
            prefix_attr(out, node, "direction");
            out.child(node, "baseType");
            out.child(node, "dimensions");
            out.child(node, "modification");
            out.child(node, "description");
        }
        "EnumerationClassSpecifier" => {
            out.text(" = enumeration(");
            if node.get_flag("open") {
                out.text(":");
            } else {
                out.list(node.get_children("literals"), ", ");
            }
            out.text(")");
            out.child(node, "description");
        }
        "EnumerationLiteral" => {
            out.attr(node, "name");
            out.child(node, "description");
        }
        "DerivativeClassSpecifier" => {
            out.text(" = der(");
            out.child(node, "functionType");
            out.text(", ");
            out.text(&node.get_texts("variables").join(", "));
            out.text(")");
            out.child(node, "description");
        }
        "Composition" => composition(out, node),
        "ElementSection" => {
            if let Some(visibility) = node.get_text("visibility") {
                out.text(visibility);
                out.line();
            }
            section_items(out, node, "elements");
        }
        "EquationSection" | "AlgorithmSection" => {
            let equation = node.kind == "EquationSection";
            prefix_flag(out, node, "initial", "initial ");
            out.text(if equation { "equation" } else { "algorithm" });
            out.line();
            section_items(out, node, if equation { "equations" } else { "statements" });
        }
        "ExternalClause" => {
            out.text("external");
            if let Some(language) = node.get_text("language") {
                out.text(" ");
                out.text(language);
            }
            spaced_child(out, node, "call");
            spaced_child(out, node, "annotation");
        }
        "ExternalFunctionCall" => {
            if let Some(output) = node.get_child("output") {
                out.node(output);
                out.text(" = ");
            }
            out.attr(node, "function");
            out.text("(");
            out.list(node.get_children("arguments"), ", ");
            out.text(")");
        }
        "ImportClause" => import_clause(out, node),
        "ExtendsClause" | "ConstrainingClause" => {
            out.text(if node.kind == "ExtendsClause" {
                "extends "
            } else {
                "constrainedby "
            });
            out.child(node, "baseType");
            out.child(node, "modification");
            spaced_child(out, node, "annotation");
            out.child(node, "description");
        }
        "ComponentClause" => component_clause(out, node),
        "ComponentDeclaration" => {
            out.attr(node, "name");
            out.child(node, "dimensions");
            out.child(node, "modification");
            if let Some(condition) = node.get_child("condition") {
                out.text(" if ");
                out.node(condition);
            }
            out.child(node, "description");
        }
        "Modification" => {
            out.child(node, "classModification");
            if let Some(value) = node.get_child("value") {
                out.text(" = ");
                out.node(value);
            }
        }
        "ExpressionModificationValue" => out.child(node, "expression"),
        "BreakModificationValue" => out.text("break"),
        "ClassModification" | "ClassOrInheritanceModification" => {
            out.text("(");
            out.list(node.get_children("arguments"), ", ");
            out.text(")");
        }
        "BreakElementModification" => {
            out.text("break ");
            out.attr(node, "name");
        }
        "BreakConnectModification" => {
            out.text("break ");
            out.child(node, "connection");
        }
        "ElementModification" => {
            argument_prefixes(out, node);
            out.child(node, "name");
            out.child(node, "modification");
            spaced_child(out, node, "descriptionString");
        }
        "RedeclarationArgument" | "ReplaceableArgument" => {
            if node.kind == "RedeclarationArgument" {
                out.text("redeclare ");
            }
            argument_prefixes(out, node);
            out.child(node, "declaration");
        }
        "Description" => {
            spaced_child(out, node, "string");
            spaced_child(out, node, "annotation");
        }
        "DescriptionString" => out.text(&node.get_texts("literals").join(" + ")),
        "AnnotationClause" => {
            out.text("annotation");
            out.child(node, "modification");
        }
        _ => return false,
    }
    true
}

fn spaced_child(out: &mut Writer, node: &Node, feature: &str) {
    if let Some(child) = node.get_child(feature) {
        out.text(" ");
        out.node(child);
    }
}

fn prefix_attr(out: &mut Writer, node: &Node, feature: &str) {
    if let Some(value) = node.get_text(feature) {
        out.text(value);
        out.text(" ");
    }
}

fn prefix_flag(out: &mut Writer, node: &Node, feature: &str, prefix: &str) {
    if node.get_flag(feature) {
        out.text(prefix);
    }
}

fn element_prefixes(out: &mut Writer, node: &Node) {
    prefix_flag(out, node, "redeclarePrefix", "redeclare ");
    prefix_flag(out, node, "finalPrefix", "final ");
    prefix_flag(out, node, "innerPrefix", "inner ");
    prefix_flag(out, node, "outerPrefix", "outer ");
    prefix_flag(out, node, "replaceablePrefix", "replaceable ");
}

fn argument_prefixes(out: &mut Writer, node: &Node) {
    prefix_flag(out, node, "eachPrefix", "each ");
    prefix_flag(out, node, "finalPrefix", "final ");
}

fn class_definition(out: &mut Writer, node: &Node) {
    element_prefixes(out, node);
    prefix_flag(out, node, "encapsulated", "encapsulated ");
    prefix_flag(out, node, "partial", "partial ");
    prefix_attr(out, node, "purity");
    prefix_flag(out, node, "operatorPrefix", "operator ");
    prefix_flag(out, node, "expandable", "expandable ");
    out.attr(node, "restriction");
    out.text(" ");
    if node
        .get_child("specifier")
        .is_some_and(|specifier| specifier.kind == "ExtendedClassSpecifier")
    {
        out.text("extends ");
    }
    out.attr(node, "name");
    out.child(node, "specifier");
    spaced_child(out, node, "constraint");
}

fn long_class(out: &mut Writer, node: &Node) {
    out.child(node, "modification");
    spaced_child(out, node, "descriptionString");
    out.line();
    out.child(node, "composition");
    out.text("end ");
    out.attr(node, "closingName");
}

fn composition(out: &mut Writer, node: &Node) {
    for section in node.get_children("sections") {
        out.node(section);
    }
    out.indent();
    for feature in ["external", "annotation"] {
        if let Some(child) = node.get_child(feature) {
            terminated(out, child);
        }
    }
    out.dedent();
}

fn terminated(out: &mut Writer, node: &Node) {
    out.node(node);
    out.text(";");
    out.line();
}

fn section_items(out: &mut Writer, node: &Node, feature: &str) {
    out.indent();
    for item in node.get_children(feature) {
        terminated(out, item);
    }
    out.dedent();
}

fn import_clause(out: &mut Writer, node: &Node) {
    out.text("import ");
    if let Some(alias) = node.get_text("alias") {
        out.text(alias);
        out.text(" = ");
    }
    out.child(node, "path");
    if node.get_flag("wildcard") {
        out.text(".*");
    } else {
        let selected = node.get_texts("selectedNames");
        if !selected.is_empty() {
            out.text(".{");
            out.text(&selected.join(", "));
            out.text("}");
        }
    }
    out.child(node, "description");
}

fn component_clause(out: &mut Writer, node: &Node) {
    element_prefixes(out, node);
    prefix_attr(out, node, "connectorPrefix");
    prefix_attr(out, node, "variability");
    prefix_attr(out, node, "direction");
    out.child(node, "typeSpecifier");
    out.child(node, "dimensions");
    out.text(" ");
    out.list(node.get_children("components"), ", ");
    spaced_child(out, node, "constraint");
}
