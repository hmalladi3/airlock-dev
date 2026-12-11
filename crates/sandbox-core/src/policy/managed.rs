//! Signed managed policy (POL-MGD).

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use base64::Engine;

use super::parse::{MAX_POLICY_BYTES, parse_layer};
use super::paths::{canonicalize, is_within, volume_is_case_insensitive};
use super::trust::{atomic_write, sha256};
use super::{LayerKind, LoadContext, PolicyError, PolicyLayer, PolicyProvider, Source, TrustClass};

/// Loads a minisign-signed bundle configured by the user layer's `[managed]` table.
#[derive(Debug, Clone)]
pub struct SignedFileProvider {
    pub path: PathBuf,
    /// minisign public key, base64 (`RW…`).
    pub pubkey: String,
    /// Where the highest accepted `bundle_version` per key is recorded (POL-MGD-004).
    pub state_dir: PathBuf,
    /// Write grants of the other layers, for POL-MGD-005.
    pub write_grants: Vec<PathBuf>,
}

impl SignedFileProvider {
    fn err(&self, spec: &'static str, message: impl Into<String>) -> PolicyError {
        PolicyError {
            spec,
            file: Some(self.path.clone()),
            line: None,
            col: None,
            message: message.into(),
        }
    }

    fn version_file(&self) -> PathBuf {
        self.state_dir
            .join("managed")
            .join(hex::encode(sha256(self.pubkey.trim().as_bytes())))
    }

    /// POL-MGD-005: never inside `{project}`, `{tmp}` or a write grant.
    fn check_location(&self, ctx: &LoadContext) -> Result<(), PolicyError> {
        let bundle = canonicalize(&self.path);
        let outer = [ctx.project_root.clone(), ctx.tmp_dir.clone()]
            .into_iter()
            .chain(self.write_grants.iter().cloned());
        for o in outer {
            let o = canonicalize(&o);
            if is_within(&bundle, &o, volume_is_case_insensitive(&o)) {
                return Err(self.err(
                    "POL-MGD-005",
                    format!(
                        "the managed bundle lies inside a writable location ({})",
                        o.display()
                    ),
                ));
            }
        }
        Ok(())
    }

    /// POL-MGD-001 to POL-MGD-003.
    fn verify(&self, bundle: &[u8], sig_text: &str) -> Result<(), PolicyError> {
        let bad = |why: &str| self.err("POL-MGD-003", format!("managed bundle signature: {why}"));
        if let Some(line) = sig_text.lines().nth(1)
            && let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(line.trim())
            && raw.starts_with(b"Ed")
        {
            return Err(self.err("POL-MGD-002", "legacy (non-prehashed) minisign signatures are not accepted; re-sign with `minisign -S` (prehashed)"));
        }
        let sig = minisign_verify::Signature::decode(sig_text).map_err(|e| bad(&e.to_string()))?;
        let pk = minisign_verify::PublicKey::from_base64(self.pubkey.trim())
            .map_err(|e| bad(&format!("bad public key: {e}")))?;
        pk.verify(bundle, &sig, false)
            .map_err(|e| bad(&e.to_string()))
    }
}

impl PolicyProvider for SignedFileProvider {
    fn id(&self) -> &str {
        "managed"
    }
    fn trust(&self) -> TrustClass {
        TrustClass::Trusted
    }
    // @spec POL-MGD-001, POL-MGD-002, POL-MGD-003, POL-MGD-004, POL-MGD-005
    fn load(&self, ctx: &LoadContext) -> Result<Vec<PolicyLayer>, PolicyError> {
        self.check_location(ctx)?;
        let bundle = fs::read(&self.path).map_err(|e| {
            self.err(
                "POL-MGD-003",
                format!("cannot read the managed bundle: {e}"),
            )
        })?;
        if bundle.len() > MAX_POLICY_BYTES {
            return Err(self.err("POL-FILE-002", "the managed bundle is larger than 256 KiB"));
        }
        let mut sig_path = self.path.as_os_str().to_owned();
        sig_path.push(".minisig");
        let sig = fs::read_to_string(&sig_path).map_err(|e| {
            self.err(
                "POL-MGD-003",
                format!("cannot read the bundle signature: {e}"),
            )
        })?;
        self.verify(&bundle, &sig)?;

        let src = Source {
            provider: "managed".into(),
            location: self.path.to_string_lossy().into_owned(),
        };
        let mut layer = parse_layer(&bundle, LayerKind::Managed, src)?;
        layer.kind = Some(LayerKind::Managed);
        let version = layer
            .bundle_version
            .expect("parse_layer requires bundle_version for managed bundles");

        let vf = self.version_file();
        let recorded: Option<u64> = match fs::read_to_string(&vf) {
            Ok(s) => Some(s.trim().parse().map_err(|_| {
                self.err(
                    "POL-MGD-004",
                    format!("{}: unreadable anti-rollback record", vf.display()),
                )
            })?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(self.err("POL-MGD-004", format!("{}: {e}", vf.display()))),
        };
        if let Some(r) = recorded {
            if version < r {
                return Err(self.err(
                    "POL-MGD-004",
                    format!("bundle_version {version} is lower than the accepted {r} (rollback)"),
                ));
            }
            if version == r {
                return Ok(vec![layer]);
            }
        }
        let dir = vf.parent().unwrap();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .and_then(|_| atomic_write(dir, &vf, format!("{version}\n").as_bytes()))
            .map_err(|e| self.err("POL-MGD-004", format!("cannot record bundle_version: {e}")))?;
        Ok(vec![layer])
    }
}
