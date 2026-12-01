use crate::{Diagnostic, ParseResult, Span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Identifier,
    Keyword,
    String,
    Integer,
    Real,
    Symbol,
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Token {
    pub kind: Kind,
    pub span: Span,
}

pub(crate) const RESERVED_TYPES: &[&str] = &["Boolean", "Integer", "Real", "String"];

pub(crate) fn identifier_key(spelling: &str) -> String {
    if !spelling.starts_with('\'') {
        return spelling.to_owned();
    }
    let mut normalized = String::with_capacity(spelling.len());
    let mut chars = spelling.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(escaped) = chars.next()
        {
            if escaped != '?' && escaped != '"' {
                normalized.push(ch);
            }
            normalized.push(escaped);
        } else {
            normalized.push(ch);
        }
    }
    normalized
}

fn keyword(word: &str) -> bool {
    matches!(
        word,
        "algorithm"
            | "and"
            | "annotation"
            | "block"
            | "break"
            | "class"
            | "connect"
            | "connector"
            | "constant"
            | "constrainedby"
            | "der"
            | "discrete"
            | "each"
            | "else"
            | "elseif"
            | "elsewhen"
            | "encapsulated"
            | "end"
            | "enumeration"
            | "equation"
            | "expandable"
            | "extends"
            | "external"
            | "false"
            | "final"
            | "flow"
            | "for"
            | "function"
            | "if"
            | "import"
            | "impure"
            | "in"
            | "initial"
            | "inner"
            | "input"
            | "loop"
            | "model"
            | "not"
            | "operator"
            | "or"
            | "outer"
            | "output"
            | "package"
            | "parameter"
            | "partial"
            | "protected"
            | "public"
            | "pure"
            | "record"
            | "redeclare"
            | "replaceable"
            | "return"
            | "stream"
            | "then"
            | "time"
            | "true"
            | "type"
            | "when"
            | "while"
            | "within"
    )
}

pub(crate) fn lex(resource: &str, source: &str) -> ParseResult<Vec<Token>> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut cursor = if source.starts_with('\u{feff}') { 3 } else { 0 };
    while let Some(&byte) = bytes.get(cursor) {
        let start = cursor;
        let error = |end, message: &str| Diagnostic {
            resource: resource.into(),
            span: Span { start, end },
            code: "lexical",
            message: message.into(),
        };
        let (kind, end) = match byte {
            b' ' | b'\t' | b'\n' | b'\r' => {
                cursor += 1;
                continue;
            }
            b'/' if bytes.get(cursor + 1) == Some(&b'/') => {
                cursor = cursor
                    + 2
                    + bytes[cursor + 2..]
                        .iter()
                        .take_while(|&&c| !matches!(c, b'\r' | b'\n'))
                        .count();
                continue;
            }
            b'/' if bytes.get(cursor + 1) == Some(&b'*') => {
                let Some(end) = source[cursor + 2..].find("*/") else {
                    return Err(error(source.len(), "unterminated block comment"));
                };
                cursor += end + 4;
                continue;
            }
            b'\'' | b'"' => {
                let end =
                    quoted(source, cursor, byte).map_err(|(end, message)| error(end, message))?;
                (
                    if byte == b'\'' {
                        Kind::Identifier
                    } else {
                        Kind::String
                    },
                    end,
                )
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let end = start
                    + bytes[start..]
                        .iter()
                        .take_while(|&&c| c.is_ascii_alphanumeric() || c == b'_')
                        .count();
                let kind = if keyword(&source[start..end]) {
                    Kind::Keyword
                } else {
                    Kind::Identifier
                };
                (kind, end)
            }
            b'0'..=b'9' => numeric(bytes, start),
            b'.' if bytes.get(start + 1).is_some_and(u8::is_ascii_digit) => numeric(bytes, start),
            b'.' | b':' | b'<' | b'>' | b'=' => {
                let pair = bytes.get(start..start + 2);
                let size = if matches!(
                    pair,
                    Some(
                        b".+"
                            | b".-"
                            | b".*"
                            | b"./"
                            | b".^"
                            | b":="
                            | b"<="
                            | b">="
                            | b"=="
                            | b"<>"
                    )
                ) {
                    2
                } else {
                    1
                };
                (Kind::Symbol, start + size)
            }
            b';' | b',' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'+' | b'-' | b'*' | b'/'
            | b'^' => (Kind::Symbol, start + 1),
            _ => {
                let end = source[start..]
                    .chars()
                    .next()
                    .map_or(start, |ch| start + ch.len_utf8());
                return Err(error(
                    end,
                    "character is outside the Modelica token alphabet",
                ));
            }
        };
        tokens.push(Token {
            kind,
            span: Span { start, end },
        });
        cursor = end;
    }
    tokens.push(Token {
        kind: Kind::Eof,
        span: Span {
            start: source.len(),
            end: source.len(),
        },
    });
    Ok(tokens)
}

fn quoted(source: &str, start: usize, delimiter: u8) -> Result<usize, (usize, &'static str)> {
    let bytes = source.as_bytes();
    let mut cursor = start + 1;
    while let Some(&byte) = bytes.get(cursor) {
        if byte == delimiter {
            return Ok(cursor + 1);
        }
        if byte == b'\\' {
            let Some(&escape) = bytes.get(cursor + 1) else {
                break;
            };
            if !matches!(
                escape,
                b'\'' | b'"' | b'?' | b'\\' | b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v'
            ) {
                let end = cursor + 1 + source[cursor + 1..].chars().next().unwrap().len_utf8();
                return Err((end, "invalid quoted escape sequence"));
            }
            cursor += 2;
        } else if delimiter == b'\''
            && !(byte.is_ascii_alphanumeric() || b"_ \".,:;!?@#$+-*/^=&|~%<>()[]{}".contains(&byte))
        {
            let end = cursor + source[cursor..].chars().next().unwrap().len_utf8();
            return Err((end, "invalid character in a quoted identifier"));
        } else {
            cursor += 1;
        }
    }
    Err((source.len(), "unterminated quoted token"))
}

fn numeric(bytes: &[u8], start: usize) -> (Kind, usize) {
    fn digits(bytes: &[u8], cursor: usize) -> usize {
        cursor
            + bytes[cursor..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count()
    }
    let mut cursor = digits(bytes, start);
    let mut kind = Kind::Integer;
    if bytes.get(cursor) == Some(&b'.') {
        cursor = digits(bytes, cursor + 1);
        kind = Kind::Real;
    }
    if matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        let exponent = cursor + 1;
        let digit_start = exponent + usize::from(matches!(bytes.get(exponent), Some(b'+' | b'-')));
        let end = digits(bytes, digit_start);
        if end > digit_start {
            cursor = end;
            kind = Kind::Real;
        }
    }
    (kind, cursor)
}
