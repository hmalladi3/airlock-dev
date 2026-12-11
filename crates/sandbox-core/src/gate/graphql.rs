//! GraphQL classification (GATE-GQL).

use super::GraphqlOp;
use crate::http::Request;

/// The operation texts of a request (GATE-GQL-001). `None` when the request carries none.
// @spec GATE-GQL-001
pub fn operation_texts(req: &Request) -> Option<Vec<String>> {
    let _ = req;
    todo!()
}

/// Mutation if any top-level operation is a mutation or subscription, or the text can't be
/// lexed or parsed (GATE-GQL-002/003).
// @spec GATE-GQL-002, GATE-GQL-003
pub fn classify(text: &str) -> GraphqlOp {
    let _ = text;
    todo!()
}

/// The request's class, combining every operation text; undecodable or oversized bodies are
/// mutations (GATE-BUF-002).
// @spec GATE-BUF-002
pub fn classify_request(req: &Request) -> Option<GraphqlOp> {
    let _ = req;
    todo!()
}
