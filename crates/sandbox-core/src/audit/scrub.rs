//! The scrubber (AUD-SCRUB).
//!
//! Registered credential values are matched in every form AUD-SCRUB-002 lists. Raw, hex and
//! base64 forms are literal searches. Percent-encoded and JSON-escaped forms are matched by
//! decoding the text into a view that remembers where each decoded byte came from, searching
//! the view for the raw value, and mapping the match back. That catches mixed and partial
//! encodings (`p%C3%A4ss`, `ä`, `\/`) without enumerating variants.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use regex::Regex;

/// Values shorter than this are not matched by substring (AUD-SCRUB-002).
pub const MIN_SECRET_LEN: usize = 8;

#[derive(Debug, Clone)]
struct Secret {
    name: String,
    raw: Vec<u8>,
    /// Base64 characters determined only by the value's bytes, per alignment and alphabet.
    b64_cores: Vec<Vec<u8>>,
    hex_lower: Vec<u8>,
}

/// Redacts registered credential values in all their encodings, well-known token formats, and
/// secret-bearing argv values.
#[derive(Debug, Default, Clone)]
pub struct Scrubber {
    secrets: Vec<Secret>,
}

const ARGV_REDACTED: &str = "[REDACTED:argv]";
const ARGV_NAMES: [&str; 6] = ["token", "key", "secret", "passw", "auth", "cred"];

/// The audit token patterns (AUD-SCRUB-005): (kind, regex source). CRED reuses them for the
/// secret heuristic and response scrubbing.
pub const TOKEN_PATTERNS: [(&str, &str); 9] = [
    (
        "private-key",
        r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----(?s:.*?)(?:-----END [A-Z0-9 ]*PRIVATE KEY-----|\z)",
    ),
    (
        "github",
        r"(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{22,})",
    ),
    ("anthropic", r"\bsk-ant-[A-Za-z0-9_\-]{20,}"),
    ("api-key", r"\bsk-[A-Za-z0-9_\-]{20,}"),
    ("aws", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    ("slack", r"\bxox[abpr]-[A-Za-z0-9\-]{10,}"),
    (
        "jwt",
        r"\beyJ[A-Za-z0-9_\-]{4,}\.[A-Za-z0-9_\-]{4,}\.[A-Za-z0-9_\-]{4,}",
    ),
    (
        "slack-webhook",
        r"hooks\.slack\.com/services/[A-Za-z0-9_/\-]+",
    ),
    (
        "telegram-bot",
        r"api\.telegram\.org/bot[0-9]+:[A-Za-z0-9_\-]+",
    ),
];

static PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    TOKEN_PATTERNS
        .iter()
        .map(|(k, r)| (*k, Regex::new(r).expect("pattern compiles")))
        .collect()
});

/// A literal that every match of the corresponding `TOKEN_PATTERNS` entry contains. Checking
/// these first keeps the common case (an ordinary value) from compiling the regexes, which costs
/// about 0.4 ms of start-up.
const ANCHORS: [&[&str]; 9] = [
    &["-----BEGIN "],
    &["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"],
    &["sk-ant-"],
    &["sk-"],
    &["AKIA", "ASIA"],
    &["xoxa-", "xoxb-", "xoxp-", "xoxr-"],
    &["eyJ"],
    &["hooks.slack.com/services/"],
    &["api.telegram.org/bot"],
];

/// Whether `s` matches any audit token pattern.
pub fn matches_token_pattern(s: &str) -> bool {
    if !ANCHORS.iter().flat_map(|a| a.iter()).any(|a| s.contains(a)) {
        return false;
    }
    PATTERNS.iter().any(|(_, re)| re.is_match(s))
}

/// The literal encodings of `value` that AUD-SCRUB-002 covers: raw, base64 cores in every
/// alignment and alphabet, hex (both cases) and fully percent-encoded (both cases).
pub fn literal_variants(value: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![value.to_vec()];
    let mut push = |v: Vec<u8>| {
        if !v.is_empty() && !out.contains(&v) {
            out.push(v);
        }
    };
    for c in b64_cores(value) {
        push(c);
    }
    push(hex::encode(value).into_bytes());
    push(hex::encode_upper(value).into_bytes());
    push(
        value
            .iter()
            .flat_map(|b| format!("%{b:02X}").into_bytes())
            .collect(),
    );
    push(
        value
            .iter()
            .flat_map(|b| format!("%{b:02x}").into_bytes())
            .collect(),
    );
    out
}

/// One decoded byte and the source span it came from.
struct View {
    bytes: Vec<u8>,
    src: Vec<(usize, usize)>,
}

fn hex_val(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

fn pct_view(s: &[u8]) -> View {
    let mut v = View {
        bytes: Vec::with_capacity(s.len()),
        src: Vec::with_capacity(s.len()),
    };
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'%'
            && let (Some(h), Some(l)) = (
                s.get(i + 1).and_then(|b| hex_val(*b)),
                s.get(i + 2).and_then(|b| hex_val(*b)),
            )
        {
            v.bytes.push(h << 4 | l);
            v.src.push((i, i + 3));
            i += 3;
            continue;
        }
        v.bytes.push(s[i]);
        v.src.push((i, i + 1));
        i += 1;
    }
    v
}

fn hex4(s: &[u8], i: usize) -> Option<u16> {
    let h = s.get(i..i + 4)?;
    let mut v = 0u16;
    for b in h {
        v = v << 4 | hex_val(*b)? as u16;
    }
    Some(v)
}

fn json_view(s: &[u8]) -> View {
    let mut v = View {
        bytes: Vec::with_capacity(s.len()),
        src: Vec::with_capacity(s.len()),
    };
    let push_char = |v: &mut View, c: char, span: (usize, usize)| {
        let mut buf = [0u8; 4];
        for b in c.encode_utf8(&mut buf).bytes() {
            v.bytes.push(b);
            v.src.push(span);
        }
    };
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' {
            let short = match s.get(i + 1) {
                Some(b'"') => Some('"'),
                Some(b'\\') => Some('\\'),
                Some(b'/') => Some('/'),
                Some(b'b') => Some('\u{8}'),
                Some(b'f') => Some('\u{c}'),
                Some(b'n') => Some('\n'),
                Some(b'r') => Some('\r'),
                Some(b't') => Some('\t'),
                _ => None,
            };
            if let Some(c) = short {
                push_char(&mut v, c, (i, i + 2));
                i += 2;
                continue;
            }
            if s.get(i + 1) == Some(&b'u')
                && let Some(cu) = hex4(s, i + 2)
            {
                if (0xD800..0xDC00).contains(&cu)
                    && s.get(i + 6) == Some(&b'\\')
                    && s.get(i + 7) == Some(&b'u')
                    && let Some(lo) = hex4(s, i + 8)
                    && (0xDC00..0xE000).contains(&lo)
                {
                    let c = 0x10000 + ((cu as u32 - 0xD800) << 10) + (lo as u32 - 0xDC00);
                    if let Some(c) = char::from_u32(c) {
                        push_char(&mut v, c, (i, i + 12));
                        i += 12;
                        continue;
                    }
                }
                if let Some(c) = char::from_u32(cu as u32) {
                    push_char(&mut v, c, (i, i + 6));
                    i += 6;
                    continue;
                }
            }
        }
        v.bytes.push(s[i]);
        v.src.push((i, i + 1));
        i += 1;
    }
    v
}

fn find_all(hay: &[u8], needle: &[u8], mut f: impl FnMut(usize)) {
    if needle.is_empty() || hay.len() < needle.len() {
        return;
    }
    let first = needle[0];
    for i in 0..=hay.len() - needle.len() {
        if hay[i] == first && &hay[i..i + needle.len()] == needle {
            f(i);
        }
    }
}

/// The base64 characters fully determined by `value` when it starts `pad` bytes into a
/// 3-byte group (AUD-SCRUB-002: "alignment-dependent edge characters trimmed").
fn b64_cores(value: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for pad in 0..3usize {
        let mut buf = vec![0u8; pad];
        buf.extend_from_slice(value);
        let lo = (8 * pad).div_ceil(6);
        let hi = (8 * (pad + value.len())) / 6;
        for engine in [&STANDARD_NO_PAD, &URL_SAFE_NO_PAD] {
            let enc = engine.encode(&buf);
            if hi > lo && hi <= enc.len() {
                let core = enc.as_bytes()[lo..hi].to_vec();
                if !out.contains(&core) {
                    out.push(core);
                }
            }
        }
    }
    out
}

impl Scrubber {
    pub fn new() -> Scrubber {
        Scrubber::default()
    }

    /// Register a CRED-managed value (AUD-SCRUB-002, AUD-SCRUB-003). Values under 8 bytes are
    /// not matched by substring.
    // @spec AUD-SCRUB-002, AUD-SCRUB-003
    pub fn add_secret(&mut self, name: &str, value: &[u8]) {
        if value.len() < MIN_SECRET_LEN
            || self
                .secrets
                .iter()
                .any(|s| s.raw == value && s.name == name)
        {
            return;
        }
        self.secrets.push(Secret {
            name: name.to_string(),
            raw: value.to_vec(),
            b64_cores: b64_cores(value),
            hex_lower: hex::encode(value).into_bytes(),
        });
    }

    /// Apply registered values and pattern detectors (AUD-SCRUB-004, AUD-SCRUB-005).
    // @spec AUD-SCRUB-001, AUD-SCRUB-002, AUD-SCRUB-004, AUD-SCRUB-005
    pub fn scrub_str(&self, s: &str) -> String {
        let redacted = self.redact_secrets(s);
        let mut out = redacted;
        if !matches_token_pattern(&out) {
            return out;
        }
        for (kind, re) in PATTERNS.iter() {
            if re.is_match(&out) {
                out = re
                    .replace_all(&out, format!("[REDACTED:pattern:{kind}]").as_str())
                    .into_owned();
            }
        }
        out
    }

    fn redact_secrets(&self, s: &str) -> String {
        if self.secrets.is_empty() {
            return s.to_string();
        }
        let b = s.as_bytes();
        // (start, end, secret index)
        let mut spans: Vec<(usize, usize, usize)> = Vec::new();
        let lower = b.to_ascii_lowercase();
        let pct = b.contains(&b'%').then(|| pct_view(b));
        let json = b.contains(&b'\\').then(|| json_view(b));
        for (k, sec) in self.secrets.iter().enumerate() {
            find_all(b, &sec.raw, |i| spans.push((i, i + sec.raw.len(), k)));
            for core in &sec.b64_cores {
                find_all(b, core, |i| spans.push((i, i + core.len(), k)));
            }
            find_all(&lower, &sec.hex_lower, |i| {
                spans.push((i, i + sec.hex_lower.len(), k))
            });
            for view in [&pct, &json].into_iter().flatten() {
                find_all(&view.bytes, &sec.raw, |i| {
                    spans.push((view.src[i].0, view.src[i + sec.raw.len() - 1].1, k))
                });
            }
        }
        if spans.is_empty() {
            return s.to_string();
        }
        // Widen to character boundaries so the output stays valid UTF-8.
        for sp in &mut spans {
            while !s.is_char_boundary(sp.0) {
                sp.0 -= 1;
            }
            while !s.is_char_boundary(sp.1) {
                sp.1 += 1;
            }
        }
        spans.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        let mut out = String::with_capacity(s.len());
        let mut pos = 0;
        let mut i = 0;
        while i < spans.len() {
            // Merge every span overlapping this group; the longest one names the group.
            let (start, mut end, mut best) = spans[i];
            let mut best_len = end - start;
            i += 1;
            while i < spans.len() && spans[i].0 < end {
                let (st, en, k) = spans[i];
                if en - st > best_len {
                    best_len = en - st;
                    best = k;
                }
                end = end.max(en);
                i += 1;
            }
            out.push_str(&s[pos..start]);
            out.push_str("[REDACTED:");
            out.push_str(&self.secrets[best].name);
            out.push(']');
            pos = end;
        }
        out.push_str(&s[pos..]);
        out
    }

    /// Apply the argv structural rules, then [`Scrubber::scrub_str`] (AUD-SCRUB-006).
    // @spec AUD-SCRUB-006
    pub fn scrub_argv(&self, argv: &[String]) -> Vec<String> {
        let sensitive = |name: &str| {
            let n = name.to_ascii_lowercase();
            ARGV_NAMES.iter().any(|k| n.contains(k))
        };
        let mut out = Vec::with_capacity(argv.len());
        let mut redact_next = false;
        for a in argv {
            if redact_next {
                out.push(ARGV_REDACTED.to_string());
                redact_next = false;
                continue;
            }
            if a.starts_with('-') {
                let body = a.trim_start_matches('-');
                match body.split_once('=') {
                    Some((name, _)) if sensitive(name) => {
                        let eq = a.find('=').unwrap();
                        out.push(format!("{}={ARGV_REDACTED}", &a[..eq]));
                        continue;
                    }
                    None if sensitive(body) => redact_next = true,
                    _ => {}
                }
            } else if let Some((name, _)) = a.split_once('=')
                && !name.is_empty()
                && sensitive(name)
            {
                out.push(format!("{name}={ARGV_REDACTED}"));
                continue;
            }
            out.push(self.scrub_str(a));
        }
        out
    }
}

#[cfg(test)]
mod anchor_tests {
    use super::*;

    /// Every pattern's matches contain one of its anchors, so the pre-check never hides a match.
    #[test]
    fn every_sample_match_contains_an_anchor() {
        let samples = [
            "-----BEGIN RSA PRIVATE KEY-----abc",
            "ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "ghs_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "github_pat_aaaaaaaaaaaaaaaaaaaaaa",
            "sk-ant-aaaaaaaaaaaaaaaaaaaaaaaa",
            "sk-aaaaaaaaaaaaaaaaaaaaaaaa",
            "AKIAAAAAAAAAAAAAAAAA",
            "ASIAAAAAAAAAAAAAAAAA",
            "xoxb-aaaaaaaaaaaa",
            "eyJhbGci.eyJzdWIi.abcdefgh",
            "https://hooks.slack.com/services/T0/B0/x",
            "https://api.telegram.org/bot123:abc",
        ];
        for (i, (_, re)) in PATTERNS.iter().enumerate() {
            for s in samples.iter().filter(|s| re.is_match(s)) {
                for m in re.find_iter(s) {
                    assert!(
                        ANCHORS[i].iter().any(|a| m.as_str().contains(a)),
                        "pattern {i} matched {:?} without an anchor",
                        m.as_str()
                    );
                }
            }
        }
        for s in samples {
            assert!(matches_token_pattern(s), "{s}");
        }
        assert!(!matches_token_pattern("/usr/local/bin:/usr/bin"));
    }
}
