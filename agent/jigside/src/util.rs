// SPDX-License-Identifier: GPL-2.0-only
//! Small things more than one piece needs, in both programs: the mechanic's and
//! the tester's (findings 0080).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Only letters, digits and the characters in also: safe on a command line.
pub fn plain(s: &str, also: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric() || also.contains(c))
}

/// A line of progress on stderr, unless quiet.
pub fn say(quiet: bool, s: &str) {
    if !quiet {
        eprintln!("  {s}");
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A path made absolute against where the program was started.
pub fn absolute(p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.is_absolute() { p } else { std::env::current_dir().unwrap_or_default().join(p) }
}

/// A TOML string of at most max characters, control characters dropped.
pub fn toml_string(s: &str, max: usize) -> String {
    let mut out = String::from("\"");
    for c in s.chars().take(max) {
        if c == '\\' || c == '"' {
            out.push('\\');
        }
        if c as u32 >= 0x20 {
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// Why a TOML file was not read, in the repo's words, with the line.
pub fn toml_error(path: &str, text: &str, e: &toml::de::Error) -> String {
    let line = e.span().map(|s| text[..s.start.min(text.len())].lines().count().max(1)).unwrap_or(0);
    let said = e.message().to_string();
    let plain = if said.contains("duplicate key") {
        "a key given twice"
    } else if said.contains("string") && (said.contains("unterminated") || said.contains("invalid basic string") || said.contains("newline")) {
        "a string not closed"
    } else {
        "not TOML the repo writes"
    };
    format!("{path} line {line}: {plain} ({})", said.trim())
}
