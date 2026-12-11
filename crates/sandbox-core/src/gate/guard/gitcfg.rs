//! A git config reader and a formatting-preserving rewriter. It never executes anything and
//! never resolves includes itself.

/// One logical line (a physical line plus its backslash continuations).
#[derive(Debug, Clone)]
pub struct Line {
    pub text: String,
    pub kind: LineKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineKind {
    /// A section header, with the entry that follows it on the same line, if any.
    Header {
        section: String,
        entry: Option<(String, String, String)>,
    },
    /// `key` is the full canonical key; `name` the name as written; `value` the raw value.
    Entry {
        key: String,
        name: String,
        value: String,
    },
    Other,
}

/// Strip a comment that starts outside quotes, and surrounding whitespace.
fn value_text(s: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut esc = false;
    for c in s.chars() {
        if esc {
            out.push(c);
            esc = false;
            continue;
        }
        match c {
            '\\' => {
                esc = true;
                out.push(c);
            }
            '"' => {
                quoted = !quoted;
                out.push(c);
            }
            '#' | ';' if !quoted => break,
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// `name [= value]`; `None` if it isn't an entry.
fn entry(s: &str) -> Option<(String, String)> {
    let t = s.trim_start();
    let end = t
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(t.len());
    if end == 0 || !t.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    let name = &t[..end];
    let rest = t[end..].trim_start();
    let value = if let Some(v) = rest.strip_prefix('=') {
        value_text(v)
    } else if rest.is_empty() || rest.starts_with('#') || rest.starts_with(';') {
        String::new()
    } else {
        return None;
    };
    Some((name.to_string(), value))
}

/// `[section]`, `[section "sub"]` or `[section.sub]`: the canonical section and the rest of
/// the line after `]`.
fn header(s: &str) -> Option<(String, &str)> {
    let t = s.trim_start().strip_prefix('[')?;
    let (inside, rest) = if let Some(q) = t.find('"') {
        let close = q + 1 + t[q + 1..].find('"')?;
        let after = &t[close + 1..];
        let rb = after.find(']')?;
        (&t[..close + 1], &after[rb + 1..])
    } else {
        let rb = t.find(']')?;
        (&t[..rb], &t[rb + 1..])
    };
    let section = match inside.find('"') {
        Some(q) => {
            let sec = inside[..q].trim().to_ascii_lowercase();
            let sub = inside[q + 1..inside.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
            format!("{sec}.{sub}")
        }
        None => match inside.trim().split_once('.') {
            Some((a, b)) => format!("{}.{}", a.to_ascii_lowercase(), b.to_ascii_lowercase()),
            None => inside.trim().to_ascii_lowercase(),
        },
    };
    Some((section, rest))
}

fn continued(s: &str) -> bool {
    let t = s.trim_end_matches(['\n', '\r']);
    t.ends_with('\\') && !t.ends_with("\\\\")
}

pub fn parse(bytes: &[u8]) -> Vec<Line> {
    let text = String::from_utf8_lossy(bytes);
    let mut out: Vec<Line> = Vec::new();
    let mut section = String::new();
    let mut phys = text.split_inclusive('\n').peekable();
    while let Some(first) = phys.next() {
        let mut t = first.to_string();
        while continued(&t) {
            match phys.next() {
                Some(n) => t.push_str(n),
                None => break,
            }
        }
        let logical = t.replace("\\\r\n", "").replace("\\\n", "");
        let kind = if let Some((sec, rest)) = header(&logical) {
            section = sec.clone();
            let entry =
                entry(rest).map(|(n, v)| (format!("{sec}.{}", n.to_ascii_lowercase()), n, v));
            LineKind::Header {
                section: sec,
                entry,
            }
        } else if let Some((n, v)) = entry(&logical).filter(|_| !section.is_empty()) {
            LineKind::Entry {
                key: format!("{section}.{}", n.to_ascii_lowercase()),
                name: n,
                value: v,
            }
        } else {
            LineKind::Other
        };
        out.push(Line { text: t, kind });
    }
    out
}

/// Every (key, value) in order.
pub fn entries(lines: &[Line]) -> Vec<(String, String)> {
    lines
        .iter()
        .filter_map(|l| match &l.kind {
            LineKind::Entry { key, value, .. } => Some((key.clone(), value.clone())),
            LineKind::Header {
                entry: Some((key, _, value)),
                ..
            } => Some((key.clone(), value.clone())),
            _ => None,
        })
        .collect()
}

/// The unquoted value.
pub fn unquote(v: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in v.chars() {
        if esc {
            out.push(match c {
                'n' => '\n',
                't' => '\t',
                o => o,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c != '"' {
            out.push(c);
        }
    }
    out
}

/// The canonical section of a key (everything before the last dot).
fn section_of(key: &str) -> &str {
    key.rsplit_once('.').map(|(s, _)| s).unwrap_or(key)
}

/// Header text for a canonical section.
fn header_text(section: &str) -> String {
    match section.split_once('.') {
        Some((s, sub)) => format!(
            "[{s} \"{}\"]\n",
            sub.replace('\\', "\\\\").replace('"', "\\\"")
        ),
        None => format!("[{section}]\n"),
    }
}

/// Rewrite `current` with every key for which `dangerous` holds restored to its values in
/// `snapshot`. `None` when none differs.
pub fn revert(
    snapshot: &[u8],
    current: &[u8],
    dangerous: impl Fn(&str) -> bool,
) -> Option<(Vec<u8>, Vec<String>)> {
    let snap = parse(snapshot);
    let cur = parse(current);
    let vals = |lines: &[Line], k: &str| -> Vec<String> {
        entries(lines)
            .into_iter()
            .filter(|(key, _)| key == k)
            .map(|(_, v)| v)
            .collect()
    };
    // Snapshot entries by key, with the names as written.
    let mut snap_lines: Vec<(String, String, String)> = Vec::new();
    for l in &snap {
        match &l.kind {
            LineKind::Entry { key, name, value } => {
                snap_lines.push((key.clone(), name.clone(), value.clone()))
            }
            LineKind::Header {
                entry: Some((key, name, value)),
                ..
            } => snap_lines.push((key.clone(), name.clone(), value.clone())),
            _ => {}
        }
    }
    let mut keys: Vec<String> = Vec::new();
    for (k, _) in entries(&cur).into_iter().chain(entries(&snap)) {
        let k_lower = k.to_ascii_lowercase();
        if dangerous(&k_lower) && !keys.contains(&k) && vals(&cur, &k) != vals(&snap, &k) {
            keys.push(k);
        }
    }
    if keys.is_empty() {
        return None;
    }
    let restore = |k: &str| -> String {
        snap_lines
            .iter()
            .filter(|(key, _, _)| key == k)
            .map(|(_, n, v)| {
                if v.is_empty() {
                    format!("\t{n}\n")
                } else {
                    format!("\t{n} = {v}\n")
                }
            })
            .collect()
    };
    let mut placed: Vec<&str> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    // Per header: index in `out`, entries seen, entries kept.
    let mut sections: Vec<(usize, usize, usize)> = Vec::new();
    for l in &cur {
        match &l.kind {
            LineKind::Header { entry, .. } => {
                let (seen, kept) = match entry {
                    Some((k, _, _)) if keys.contains(k) => {
                        let mut t = l.text.clone();
                        if let Some(rb) = t.rfind(']') {
                            t.truncate(rb + 1);
                            t.push('\n');
                        }
                        out.push(t);
                        sections.push((out.len() - 1, 1, 0));
                        if !placed.contains(&k.as_str()) {
                            placed.push(k);
                            let r = restore(k);
                            if !r.is_empty() {
                                out.push(r);
                                if let Some(s) = sections.last_mut() {
                                    s.2 += 1;
                                }
                            }
                        }
                        continue;
                    }
                    Some(_) => (1, 1),
                    None => (0, 0),
                };
                out.push(l.text.clone());
                sections.push((out.len() - 1, seen, kept));
            }
            LineKind::Entry { key, .. } => {
                if let Some(s) = sections.last_mut() {
                    s.1 += 1;
                }
                if keys.contains(key) {
                    if !placed.contains(&key.as_str()) {
                        placed.push(key);
                        let r = restore(key);
                        if !r.is_empty() {
                            out.push(r);
                            if let Some(s) = sections.last_mut() {
                                s.2 += 1;
                            }
                        }
                    }
                } else {
                    out.push(l.text.clone());
                    if let Some(s) = sections.last_mut() {
                        s.2 += 1;
                    }
                }
            }
            LineKind::Other => out.push(l.text.clone()),
        }
    }
    // Drop headers whose entries were all removed here.
    for (idx, seen, kept) in sections.iter().rev() {
        if *seen > 0 && *kept == 0 {
            out.remove(*idx);
        }
    }
    // Snapshot values for keys absent from the current file.
    for k in &keys {
        if !placed.contains(&k.as_str()) {
            let r = restore(k);
            if !r.is_empty() {
                if out.last().is_some_and(|l| !l.ends_with('\n')) {
                    out.push("\n".into());
                }
                out.push(header_text(section_of(k)));
                out.push(r);
            }
        }
    }
    Some((
        out.concat().into_bytes(),
        keys.iter().map(|k| k.to_ascii_lowercase()).collect(),
    ))
}
