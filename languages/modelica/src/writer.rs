mod behavior;
mod declarations;

use crate::Node;
use std::fmt;

#[derive(Debug)]
pub struct WriteError(String);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

/// Write typed Modelica nodes using canonical layout. A stored definition can
/// be reparsed with `parse`; lexical comments are recorded by the source document.
pub fn write_modelica(node: &Node) -> Result<String, WriteError> {
    let mut writer = Writer::default();
    writer.node(node);
    if let Some(error) = writer.error {
        return Err(error);
    }
    if node.kind == "StoredDefinition" {
        writer.line();
        let parsed = crate::parse("memory:written.mo", &writer.output)
            .map_err(|error| WriteError(format!("cannot emit Modelica: {error}")))?;
        if !node.structurally_eq(parsed.root()) {
            return Err(WriteError(
                "emitted text changes the authored Modelica graph".into(),
            ));
        }
    }
    Ok(writer.output)
}

#[derive(Default)]
struct Writer {
    output: String,
    error: Option<WriteError>,
    indentation: usize,
    line_start: bool,
}

impl Writer {
    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.line_start {
            for _ in 0..self.indentation {
                self.output.push_str("  ");
            }
            self.line_start = false;
        }
        self.output.push_str(text);
    }

    fn line(&mut self) {
        if !self.output.is_empty() && !self.line_start {
            self.output.push('\n');
            self.line_start = true;
        }
    }

    fn indent(&mut self) {
        self.indentation += 1;
    }

    fn dedent(&mut self) {
        self.indentation -= 1;
    }

    fn node(&mut self, node: &Node) {
        if self.error.is_some() {
            return;
        }
        if !(declarations::render(node, self) || behavior::render(node, self)) {
            self.error = Some(WriteError(format!("no Modelica writer for {}", node.kind)));
        }
    }

    fn child(&mut self, node: &Node, name: &str) {
        if let Some(child) = node.get_child(name) {
            self.node(child);
        }
    }

    fn list(&mut self, nodes: &[Node], separator: &str) {
        for (index, node) in nodes.iter().enumerate() {
            if index != 0 {
                self.text(separator);
            }
            self.node(node);
        }
    }

    fn attr(&mut self, node: &Node, name: &str) {
        if let Some(text) = node.get_text(name) {
            self.text(text);
        } else {
            self.error = Some(WriteError(format!("missing {}.{name}", node.kind)));
        }
    }
}
