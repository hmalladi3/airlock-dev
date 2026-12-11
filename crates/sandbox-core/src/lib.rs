//! `sandbox-core`: the policy model (POL) and audit chain (AUD) shared by every airlock
//! component, plus the two enterprise extension seams, [`policy::PolicyProvider`] and
//! [`audit::AuditSink`].

pub mod audit;
pub mod cred;
pub mod gate;
pub mod http;
pub mod policy;
pub mod proc;
pub mod spec;
pub(crate) mod sys;
