use crate::{Diagnostic, Node, ParseResult, Span};

/// Parse the unquoted contents of a Modelica 3.7 unit expression (§19.1).
/// The unit symbols retain their full spelling because determining whether
/// a prefix applies depends on the set of units supplied by the tool.
pub fn parse_unit(resource: &str, spelling: &str) -> ParseResult<Node> {
    parse_unit_at(resource, spelling, 0)
}

pub(crate) fn parse_unit_at(resource: &str, spelling: &str, start: usize) -> ParseResult<Node> {
    let mut parser = UnitParser {
        resource,
        spelling,
        start,
        cursor: 0,
    };
    let unit = parser.expression(0)?;
    if parser.cursor != spelling.len() {
        return Err(parser.error("unexpected character in unit expression"));
    }
    Ok(unit)
}

struct UnitParser<'a> {
    resource: &'a str,
    spelling: &'a str,
    start: usize,
    cursor: usize,
}

impl UnitParser<'_> {
    fn expression(&mut self, depth: usize) -> ParseResult<Node> {
        let start = self.offset();
        let numerator = self.numerator(depth)?;
        let mut unit = Node::new("UnitExpression", start).child("numerator", numerator);
        if self.eat(b'/') {
            let denominator = match self.peek() {
                Some(b'(') => self.group(depth)?,
                _ => self.factor()?,
            };
            unit = unit.child("denominator", denominator);
        }
        Ok(self.finish(unit))
    }

    fn numerator(&mut self, depth: usize) -> ParseResult<Node> {
        let start = self.offset();
        if self.eat(b'1') {
            return Ok(self.finish(Node::new("DimensionlessUnit", start)));
        }
        if self.peek() == Some(b'(') {
            return self.group(depth);
        }
        let mut factors = vec![self.factor()?];
        while self.eat(b'.') {
            factors.push(self.factor()?);
        }
        Ok(self.finish(Node::new("UnitProduct", start).children("factors", factors)))
    }

    fn group(&mut self, depth: usize) -> ParseResult<Node> {
        const MAX_GROUP_DEPTH: usize = 64;
        if depth == MAX_GROUP_DEPTH {
            return Err(self.error("unit expression nesting exceeds the parser limit"));
        }
        let start = self.offset();
        self.expect(b'(')?;
        let inner = self.expression(depth + 1)?;
        self.expect(b')')?;
        Ok(self.finish(Node::new("UnitGroup", start).child("expression", inner)))
    }

    fn factor(&mut self) -> ParseResult<Node> {
        let start = self.offset();
        let first = self.cursor;
        while matches!(self.peek(), Some(b'A'..=b'Z' | b'a'..=b'z' | b'_')) {
            self.cursor += 1;
        }
        if first == self.cursor {
            return Err(self.error("expected an ASCII unit symbol"));
        }
        let mut node =
            Node::new("UnitFactor", start).text("symbol", &self.spelling[first..self.cursor]);
        if matches!(self.peek(), Some(b'+' | b'-' | b'0'..=b'9' | b'(')) {
            node = node.child("exponent", self.exponent()?);
        }
        Ok(self.finish(node))
    }

    fn exponent(&mut self) -> ParseResult<Node> {
        let mut exponent = Node::new("UnitExponent", self.offset());
        if self.eat(b'-') {
            exponent = exponent.text("sign", "-");
        } else if self.eat(b'+') {
            exponent = exponent.text("sign", "+");
        }
        let rational = self.eat(b'(');
        exponent = exponent.text("numerator", self.integer()?);
        if rational {
            self.expect(b'/')?;
            let denominator = self.integer()?;
            if denominator.bytes().all(|digit| digit == b'0') {
                return Err(self.error("a unit exponent denominator must be nonzero"));
            }
            exponent = exponent.text("denominator", denominator);
            self.expect(b')')?;
        }
        Ok(self.finish(exponent))
    }

    fn integer(&mut self) -> ParseResult<&str> {
        let first = self.cursor;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.cursor += 1;
        }
        if self.cursor == first {
            return Err(self.error("expected an unsigned integer in a unit exponent"));
        }
        Ok(&self.spelling[first..self.cursor])
    }

    fn offset(&self) -> usize {
        self.start + self.cursor
    }

    fn finish(&self, mut node: Node) -> Node {
        node.span.end = self.offset();
        node
    }

    fn peek(&self) -> Option<u8> {
        self.spelling.as_bytes().get(self.cursor).copied()
    }

    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() != Some(byte) {
            return false;
        }
        self.cursor += 1;
        true
    }

    fn expect(&mut self, byte: u8) -> ParseResult<()> {
        if !self.eat(byte) {
            return Err(self.error(format!(
                "expected '{}' in unit expression",
                char::from(byte)
            )));
        }
        Ok(())
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        let start = self.offset();
        let length = self.spelling[self.cursor..]
            .chars()
            .next()
            .map_or(0, char::len_utf8);
        Diagnostic {
            resource: self.resource.to_string(),
            span: Span {
                start,
                end: start + length,
            },
            code: "invalid-unit",
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_units_with_exact_rational_powers() {
        let unit = parse_unit("unit test", "(m-(1/2).kg2)/(s.A+03)").unwrap();
        let numerator = unit
            .get_child("numerator")
            .unwrap()
            .get_child("expression")
            .unwrap();
        let factors = numerator
            .get_child("numerator")
            .unwrap()
            .get_children("factors");
        let exponent = factors[0].get_child("exponent").unwrap();
        assert_eq!(exponent.get_text("sign"), Some("-"));
        assert_eq!(exponent.get_text("numerator"), Some("1"));
        assert_eq!(exponent.get_text("denominator"), Some("2"));
        assert_eq!(factors[1].get_text("symbol"), Some("kg"));
        assert_eq!(
            parse_unit("unit test", "1/rad")
                .unwrap()
                .get_child("numerator")
                .unwrap()
                .kind,
            "DimensionlessUnit"
        );
        assert!(parse_unit("unit test", "Qprefix").is_ok());
    }

    #[test]
    fn rejects_malformed_unit_syntax() {
        for spelling in ["", "m s", "m/s.A", "m(2/0)", "m+", "m.1", "m/m/s", "m()"] {
            let error = parse_unit("unit test", spelling).unwrap_err();
            assert_eq!(error.code, "invalid-unit", "{spelling}");
        }
    }
}
