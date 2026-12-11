//! GraphQL classification (GATE-GQL).

use super::{GraphqlOp, percent_decode};
use crate::http::Request;

/// The operation texts of a request (GATE-GQL-001). `None` when the request carries none.
// @spec GATE-GQL-001
pub fn operation_texts(req: &Request) -> Option<Vec<String>> {
    if req.method.eq_ignore_ascii_case("GET") {
        let q = req
            .query_params()
            .into_iter()
            .find(|(k, _)| *k == "query")?
            .1;
        let plus = q.replace('+', " ");
        return Some(vec![
            String::from_utf8_lossy(&percent_decode(&plus)).into_owned(),
        ]);
    }
    let body = req.body_prefix.as_ref()?;
    let ctype = req
        .header("content-type")
        .map(|v| String::from_utf8_lossy(v).to_ascii_lowercase())
        .unwrap_or_default();
    if ctype.starts_with("application/graphql") {
        return Some(vec![String::from_utf8_lossy(&body.bytes).into_owned()]);
    }
    let v: serde_json::Value = serde_json::from_slice(&body.bytes).ok()?;
    let query = |o: &serde_json::Value| o.get("query").and_then(|q| q.as_str()).map(str::to_string);
    let texts: Vec<String> = match &v {
        serde_json::Value::Array(a) => a.iter().filter_map(query).collect(),
        o => query(o).into_iter().collect(),
    };
    (!texts.is_empty()).then_some(texts)
}

#[derive(Debug, PartialEq)]
enum Tok<'a> {
    Name(&'a str),
    Punct(u8),
    Value,
}

/// Tokenize GraphQL source; `None` on a lexical error (GATE-GQL-002).
fn lex(s: &str) -> Option<Vec<Tok<'_>>> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\n' | b'\r' | b',' => i += 1,
            0xEF if b[i..].starts_with(&[0xEF, 0xBB, 0xBF]) => i += 3,
            b'#' => {
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            b'"' if b[i..].starts_with(b"\"\"\"") => {
                i += 3;
                loop {
                    if i >= b.len() {
                        return None;
                    }
                    if b[i..].starts_with(b"\\\"\"\"") {
                        i += 4;
                    } else if b[i..].starts_with(b"\"\"\"") {
                        i += 3;
                        break;
                    } else {
                        i += 1;
                    }
                }
                out.push(Tok::Value);
            }
            b'"' => {
                i += 1;
                loop {
                    match b.get(i) {
                        None | Some(b'\n') | Some(b'\r') => return None,
                        Some(b'\\') => i += 2,
                        Some(b'"') => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
                out.push(Tok::Value);
            }
            b'.' if b[i..].starts_with(b"...") => {
                out.push(Tok::Punct(b'.'));
                i += 3;
            }
            b'!' | b'$' | b'&' | b'(' | b')' | b':' | b'=' | b'@' | b'[' | b']' | b'{' | b'|'
            | b'}' => {
                out.push(Tok::Punct(c));
                i += 1;
            }
            b'-' | b'0'..=b'9' => {
                i += 1;
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'.' | b'+' | b'-'))
                {
                    i += 1;
                }
                out.push(Tok::Value);
            }
            c if c == b'_' || c.is_ascii_alphabetic() => {
                let st = i;
                while i < b.len() && (b[i] == b'_' || b[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                out.push(Tok::Name(&s[st..i]));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The operation type of each top-level definition; `None` if the document doesn't parse.
fn definitions(toks: &[Tok<'_>]) -> Option<Vec<&'static str>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let kind = match &toks[i] {
            Tok::Punct(b'{') => "query",
            Tok::Name("query") => "query",
            Tok::Name("mutation") => "mutation",
            Tok::Name("subscription") => "subscription",
            Tok::Name("fragment") => "fragment",
            _ => return None,
        };
        if kind != "query" || toks[i] != Tok::Punct(b'{') {
            i += 1;
            // Name, variables, type condition, directives: anything up to the selection set,
            // with parentheses and brackets balanced.
            let mut depth = 0i32;
            loop {
                match toks.get(i)? {
                    Tok::Punct(b'(') | Tok::Punct(b'[') => depth += 1,
                    Tok::Punct(b')') | Tok::Punct(b']') => depth -= 1,
                    Tok::Punct(b'{') if depth == 0 => break,
                    Tok::Punct(b'}') => return None,
                    _ => {}
                }
                if depth < 0 {
                    return None;
                }
                i += 1;
            }
        }
        // The selection set, braces balanced.
        let mut depth = 0i32;
        loop {
            match toks.get(i)? {
                Tok::Punct(b'{') => depth += 1,
                Tok::Punct(b'}') => depth -= 1,
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        out.push(kind);
    }
    (!out.is_empty()).then_some(out)
}

/// Mutation if any top-level operation is a mutation or subscription, or the text can't be
/// lexed or parsed (GATE-GQL-002/003).
// @spec GATE-GQL-002, GATE-GQL-003
pub fn classify(text: &str) -> GraphqlOp {
    match lex(text).as_deref().and_then(definitions) {
        Some(defs)
            if defs.iter().all(|d| matches!(*d, "query" | "fragment"))
                && defs.contains(&"query") =>
        {
            GraphqlOp::Query
        }
        _ => GraphqlOp::Mutation,
    }
}

/// The request's class, combining every operation text; undecodable or oversized bodies are
/// mutations (GATE-BUF-002).
// @spec GATE-BUF-002
pub fn classify_request(req: &Request) -> Option<GraphqlOp> {
    let is_get = req.method.eq_ignore_ascii_case("GET");
    if !is_get && let Some(b) = &req.body_prefix {
        if b.undecodable || !b.complete {
            return Some(GraphqlOp::Mutation);
        }
        // A body with no operation we can read may still carry one.
        if !b.bytes.is_empty() && operation_texts(req).is_none() {
            return Some(GraphqlOp::Mutation);
        }
    }
    let texts = operation_texts(req)?;
    Some(
        if texts.iter().any(|t| classify(t) == GraphqlOp::Mutation) {
            GraphqlOp::Mutation
        } else {
            GraphqlOp::Query
        },
    )
}
