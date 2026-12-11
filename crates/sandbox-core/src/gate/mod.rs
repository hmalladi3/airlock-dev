//! Action gating (GATE): rules and classification, network-access and request decisions, the
//! break-glass prompt, and the project guard.

pub mod engine;
pub mod graphql;
pub mod guard;
pub mod pipeline;
pub mod push;
pub mod ui;

use crate::http::Request;
use crate::policy::{DomainPattern, LayerKind, ResolvedPolicy};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Allow,
    Prompt,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Read,
    Write,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphqlOp {
    Mutation,
    Query,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushKind {
    Delete,
    ProtectedRef,
    NonFastForward,
}

/// One alternative of a rule's match. A rule matches when any alternative does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub hosts: Vec<DomainPattern>,
    /// Empty: any method.
    pub methods: Vec<String>,
    pub path: Option<String>,
    pub graphql: Option<GraphqlOp>,
    pub git_push: Option<PushKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRule {
    pub id: String,
    pub matches: Vec<Match>,
    pub class: Class,
    pub action: Action,
    pub reason: String,
    /// The layer that supplied the rule (GATE-UI-005).
    pub layer: LayerKind,
}

impl GateRule {
    /// Whether the rule needs request inspection (GATE-RULE-002).
    pub fn inspects(&self) -> bool {
        todo!()
    }
    /// Whether the rule needs a body prefix (GATE-BUF-001).
    pub fn needs_body(&self) -> bool {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateError {
    pub spec: &'static str,
    pub message: String,
}

/// The resolved `[[gate]]` entries followed by the built-in rules.
// @spec GATE-RULE-001
pub fn rules(policy: &ResolvedPolicy) -> Result<Vec<GateRule>, GateError> {
    let _ = policy;
    todo!()
}

/// The built-in rules (GATE-BI-001), with the effective git hosts and protected refs.
// @spec GATE-BI-001, GATE-BI-002, GATE-BI-003
pub fn builtin_rules(git_hosts: &[DomainPattern]) -> Vec<GateRule> {
    let _ = git_hosts;
    todo!()
}

/// The effective git hosts: the three defaults plus `[gating] git_hosts`.
pub fn git_hosts(policy: &ResolvedPolicy) -> Vec<DomainPattern> {
    let _ = policy;
    todo!()
}

/// The effective protected-ref patterns: the defaults plus `[gating] protected_refs`.
pub fn protected_refs(policy: &ResolvedPolicy) -> Vec<String> {
    let _ = policy;
    todo!()
}

/// Hosts EGR must intercept because a rule inspects requests there (GATE-RULE-002).
// @spec GATE-RULE-002
pub fn inspection_hosts(rules: &[GateRule]) -> Vec<DomainPattern> {
    let _ = rules;
    todo!()
}

/// The decoded, dot-segment-normalized path, and whether it is ambiguous (`%2F` or `%00`).
pub fn normalize_path(raw: &str) -> (String, bool) {
    let _ = raw;
    todo!()
}

/// `*` within one segment, `**` across segments.
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let _ = (pattern, path);
    todo!()
}

/// Facts about a request a rule may need, computed by the caller (git push classes need the
/// repository; see [`push`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// `None`: not GraphQL or not inspected.
    pub graphql: Option<GraphqlOp>,
    /// The push classes present, or every class if the section was malformed or too large.
    pub push: Vec<PushKind>,
}

/// The rules matching `req` (GATE-RULE-003/004).
// @spec GATE-RULE-003, GATE-RULE-004
pub fn matching<'a>(rules: &'a [GateRule], req: &Request, facts: &Facts) -> Vec<&'a GateRule> {
    let _ = (rules, req, facts);
    todo!()
}

/// The most restrictive action among `matched`, `Allow` when none (GATE-RULE-006).
// @spec GATE-RULE-006
pub fn combined(matched: &[&GateRule]) -> Action {
    let _ = matched;
    todo!()
}
