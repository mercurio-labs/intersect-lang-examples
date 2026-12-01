use super::Writer;
use crate::Node;

pub(super) fn render(node: &Node, out: &mut Writer) -> bool {
    match node.kind.as_str() {
        "IfExpression" => {
            for (index, branch) in node.get_children("branches").iter().enumerate() {
                out.text(if index == 0 { "if " } else { " elseif " });
                out.node(branch);
            }
            out.text(" else ");
            out.child(node, "fallback");
        }
        "ExpressionBranch" => {
            out.child(node, "condition");
            out.text(" then ");
            out.child(node, "value");
        }
        "RangeExpression" => {
            out.child(node, "first");
            out.text(":");
            if let Some(step) = node.get_child("step") {
                out.node(step);
                out.text(":");
            }
            out.child(node, "last");
        }
        "UnaryExpression" => {
            out.attr(node, "operator");
            if node.get_text("operator") == Some("not") {
                out.text(" ");
            }
            out.child(node, "operand");
        }
        "BinaryExpression" => {
            out.child(node, "left");
            out.text(" ");
            out.attr(node, "operator");
            out.text(" ");
            out.child(node, "right");
        }
        "IntegerLiteral" | "RealLiteral" => {
            out.attr(node, "spelling");
            if let Some(unit) = node.get_text("unit") {
                out.text(unit);
            }
        }
        "StringLiteral" => out.attr(node, "spelling"),
        "BooleanLiteral" => out.text(if node.get_flag("value") {
            "true"
        } else {
            "false"
        }),
        "TimeExpression" | "TimeResultReference" => out.text("time"),
        "EndExpression" => out.text("end"),
        "ComponentReference" => {
            if node.get_flag("absolute") {
                out.text(".");
            }
            out.list(node.get_children("segments"), ".");
        }
        "ReferenceSegment" => {
            out.attr(node, "name");
            out.child(node, "subscripts");
        }
        "ComponentResultReference" => out.child(node, "component"),
        "DerivativeResultReference" => {
            out.text("der(");
            out.child(node, "target");
            if let Some(order) = node.get_text("order") {
                out.text(", ");
                out.text(order);
            }
            out.text(")");
        }
        "SubscriptList" => delimited(node, out, "items", "[", "]", ", "),
        "WholeSubscript" => out.text(":"),
        "ExpressionSubscript" | "OutputSlot" | "PositionalArgument" => out.child(node, "value"),
        "OutputExpressionList" => delimited(node, out, "slots", "(", ")", ", "),
        "IndexExpression" => {
            out.child(node, "base");
            out.child(node, "subscripts");
        }
        "MemberExpression" => {
            out.child(node, "base");
            out.text(".");
            out.attr(node, "member");
        }
        "MatrixExpression" => delimited(node, out, "rows", "[", "]", "; "),
        "MatrixRow" => out.list(node.get_children("values"), ", "),
        "ArrayExpression" => delimited(node, out, "elements", "{", "}", ", "),
        "ArrayComprehension" => {
            out.text("{");
            out.child(node, "element");
            out.text(" for ");
            out.list(node.get_children("indices"), ", ");
            out.text("}");
        }
        "ForIndex" => {
            out.attr(node, "name");
            if let Some(range) = node.get_child("range") {
                out.text(" in ");
                out.node(range);
            }
        }
        "CallExpression" => {
            out.child(node, "callee");
            delimited(node, out, "arguments", "(", ")", ", ");
        }
        "BuiltinCallee" => out.attr(node, "name"),
        "NamedArgument" => {
            out.attr(node, "name");
            out.text(" = ");
            out.child(node, "value");
        }
        "ReductionArgument" => {
            out.child(node, "expression");
            out.text(" for ");
            out.list(node.get_children("indices"), ", ");
        }
        "PartialApplication" => {
            out.text("function ");
            out.child(node, "target");
            delimited(node, out, "arguments", "(", ")", ", ");
        }
        "EqualityEquation" => {
            out.child(node, "left");
            out.text(" = ");
            out.child(node, "right");
            out.child(node, "description");
        }
        "CallEquation" | "CallStatement" => {
            out.child(node, "call");
            out.child(node, "description");
        }
        "ConnectEquation" => {
            out.text("connect(");
            out.child(node, "left");
            out.text(", ");
            out.child(node, "right");
            out.text(")");
            out.child(node, "description");
        }
        "IfEquation" | "IfStatement" => render_conditional(node, out, "if", "elseif"),
        "WhenEquation" | "WhenStatement" => render_conditional(node, out, "when", "elsewhen"),
        "EquationBranch" | "StatementBranch" => {
            out.child(node, "condition");
            out.text(" then");
            render_body(
                node,
                out,
                if node.kind == "EquationBranch" {
                    "equations"
                } else {
                    "statements"
                },
            );
        }
        "ElseEquationBranch" | "ElseStatementBranch" => {
            out.text("else");
            render_body(
                node,
                out,
                if node.kind == "ElseEquationBranch" {
                    "equations"
                } else {
                    "statements"
                },
            );
        }
        "ForEquation" | "ForStatement" => {
            out.text("for ");
            out.list(node.get_children("indices"), ", ");
            out.text(" loop");
            render_body(
                node,
                out,
                if node.kind == "ForEquation" {
                    "equations"
                } else {
                    "statements"
                },
            );
            out.text("end for");
            out.child(node, "description");
        }
        "WhileStatement" => {
            out.text("while ");
            out.child(node, "condition");
            out.text(" loop");
            render_body(node, out, "statements");
            out.text("end while");
            out.child(node, "description");
        }
        "ComponentAssignment" | "DerivativeAssignment" => {
            let derivative = node.kind == "DerivativeAssignment";
            if derivative {
                out.text("der(");
            }
            out.child(node, "target");
            if derivative {
                out.text(")");
            }
            out.text(" := ");
            out.child(node, "value");
            out.child(node, "description");
        }
        "TupleAssignment" => {
            out.child(node, "outputs");
            out.text(" := ");
            out.child(node, "call");
            out.child(node, "description");
        }
        "BreakStatement" => {
            out.text("break");
            out.child(node, "description");
        }
        "ReturnStatement" => {
            out.text("return");
            out.child(node, "description");
        }
        _ => return false,
    }
    true
}

fn delimited(
    node: &Node,
    out: &mut Writer,
    feature: &str,
    open: &str,
    close: &str,
    separator: &str,
) {
    out.text(open);
    out.list(node.get_children(feature), separator);
    out.text(close);
}

fn render_conditional(node: &Node, out: &mut Writer, keyword: &str, alternative: &str) {
    for (index, branch) in node.get_children("branches").iter().enumerate() {
        out.text(if index == 0 { keyword } else { alternative });
        out.text(" ");
        out.node(branch);
    }
    out.child(node, "otherwise");
    out.text("end ");
    out.text(keyword);
    out.child(node, "description");
}

fn render_body(node: &Node, out: &mut Writer, feature: &str) {
    out.line();
    out.indent();
    for item in node.get_children(feature) {
        out.node(item);
        out.text(";");
        out.line();
    }
    out.dedent();
}
