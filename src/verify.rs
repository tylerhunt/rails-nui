//! Cross-checks the curated catalog against the locally installed Rails.
//!
//! `rails new --help` takes about a second to boot, so the check runs on a
//! background thread and the result is picked up by the event loop.

use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crate::catalog::{canonical_flags, known_flags};

/// Result of comparing [`crate::catalog`] against `rails new --help`.
#[derive(Debug, Clone)]
pub enum Verification {
    /// The background check is still running.
    Pending,
    /// Rails could not be run at all; carries the reason.
    Unavailable(String),
    Done(Report),
}

#[derive(Debug, Clone)]
pub struct Report {
    /// Rails version string, e.g. `8.1.3.1`.
    pub version: String,
    /// Options the installed Rails accepts that this catalog doesn't list.
    pub unknown: Vec<String>,
    /// Options in this catalog that the installed Rails doesn't accept.
    pub stale: Vec<String>,
}

impl Report {
    pub fn is_clean(&self) -> bool {
        self.unknown.is_empty() && self.stale.is_empty()
    }
}

/// Start the check on a background thread.
pub fn spawn() -> Receiver<Verification> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(run());
    });
    rx
}

fn run() -> Verification {
    let version = match Command::new("rails").arg("--version").output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_start_matches("Rails ")
            .to_string(),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = err.lines().next().unwrap_or("`rails --version` failed").to_string();
            return Verification::Unavailable(msg);
        }
        Err(e) => return Verification::Unavailable(format!("rails not found: {e}")),
    };

    let help = match Command::new("rails").args(["new", "--help"]).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        Ok(_) => return Verification::Unavailable("`rails new --help` failed".into()),
        Err(e) => return Verification::Unavailable(format!("rails not found: {e}")),
    };

    let supported = parse_help(&help);
    let known = known_flags();

    // `--no-x` and `--skip-x` are Thor's negation spellings of `--x`; they are
    // only noise unless the positive form is itself unknown.
    let mut unknown: Vec<String> = supported
        .iter()
        .filter(|f| !known.contains(&f.as_str()))
        .filter(|f| {
            let positive = f
                .strip_prefix("--no-")
                .or_else(|| f.strip_prefix("--skip-"))
                .map(|rest| format!("--{rest}"));
            match positive {
                Some(p) => !known.contains(&p.as_str()) && !supported.contains(&p),
                None => true,
            }
        })
        .cloned()
        .collect();
    unknown.sort();
    unknown.dedup();

    let mut stale: Vec<String> = canonical_flags()
        .iter()
        .filter(|f| !supported.contains(&f.to_string()))
        .map(|f| f.to_string())
        .collect();
    stale.sort();

    Verification::Done(Report { version, unknown, stale })
}

/// Pull every long option out of Thor's help output.
///
/// Stops at the trailing `Rails options:` section, which only ever holds
/// `--help` and `--version`.
fn parse_help(help: &str) -> Vec<String> {
    let body = help.split("Rails options:").next().unwrap_or(help);
    let mut flags = Vec::new();
    for token in body.split_whitespace() {
        let token = token.trim_matches(|c| matches!(c, '[' | ']' | ',' | '(' | ')'));
        let Some(name) = token.strip_prefix("--") else { continue };
        let name = name.split('=').next().unwrap_or(name);
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        flags.push(format!("--{name}"));
    }
    flags.sort();
    flags.dedup();
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Usage:
  rails new APP_PATH [options]

Options:
                 [--skip-namespace]              # Skip namespace
  -d,            [--database=DATABASE]           # Preconfigure for selected database
                                                 # Possible values: mysql, sqlite3
  -J, --skip-js, [--skip-javascript]             # Skip JavaScript files
                 [--api], [--no-api], [--skip-api]  # API only

Rails options:
  -h, [--help], [--no-help]                      # Show this help message
";

    #[test]
    fn parses_long_flags_and_stops_before_rails_options() {
        let flags = parse_help(SAMPLE);
        assert!(flags.contains(&"--database".to_string()));
        assert!(flags.contains(&"--skip-javascript".to_string()));
        assert!(flags.contains(&"--skip-js".to_string()));
        assert!(!flags.contains(&"--help".to_string()));
    }

    #[test]
    fn strips_bracket_and_comma_noise() {
        assert_eq!(parse_help("[--api],"), vec!["--api".to_string()]);
    }
}
