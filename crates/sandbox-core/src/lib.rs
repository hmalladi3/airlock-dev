//! `sandbox-core`: the policy model (POL) and audit chain (AUD) shared by every airlock
//! component, plus the two enterprise extension seams, [`policy::PolicyProvider`] and
//! [`audit::AuditSink`].

pub mod audit;
pub mod policy;
pub(crate) mod sys;
