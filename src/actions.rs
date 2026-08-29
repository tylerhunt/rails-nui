//! Side effects: clipboard, `.railsrc` writing, and running the generator.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Copy text to the system clipboard.
///
/// Tries the usual platform helpers first, then falls back to the OSC 52
/// terminal escape, which works over SSH and in most modern terminals.
pub fn copy_to_clipboard(text: &str) -> Result<String, String> {
    const HELPERS: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
        ("pbcopy", &[]),
    ];

    for (program, args) in HELPERS {
        let spawned = Command::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = spawned else { continue };
        let wrote = child
            .stdin
            .take()
            .map(|mut stdin| stdin.write_all(text.as_bytes()))
            .transpose();
        if wrote.is_ok() && child.wait().map(|s| s.success()).unwrap_or(false) {
            return Ok(format!("Copied to clipboard via {program}"));
        }
    }

    osc52(text).map(|()| "Copied to clipboard via OSC 52".to_string()).map_err(|e| e.to_string())
}

/// Ask the terminal itself to set the clipboard.
fn osc52(text: &str) -> io::Result<()> {
    let mut out = io::stdout();
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
    out.flush()
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = u32::from_be_bytes([0, b[0], b[1], b[2]]);
        let indices = [n >> 18 & 63, n >> 12 & 63, n >> 6 & 63, n & 63];
        for (i, index) in indices.iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[*index as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Where `rails new` reads its default options from.
///
/// Rails prefers `$XDG_CONFIG_HOME/rails/railsrc` when `XDG_CONFIG_HOME` is
/// set, and `~/.railsrc` otherwise.
pub fn railsrc_path() -> Option<PathBuf> {
    match env::var_os("XDG_CONFIG_HOME") {
        Some(xdg) if !xdg.is_empty() => Some(PathBuf::from(xdg).join("rails").join("railsrc")),
        _ => env::var_os("HOME").map(|home| PathBuf::from(home).join(".railsrc")),
    }
}

/// Read the rc file, returning `None` when it doesn't exist yet.
pub fn read_railsrc(path: &PathBuf) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// Write flags to the rc file, one per line.
pub fn write_railsrc(path: &PathBuf, flags: &[String], append: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = flags.iter().map(|f| format!("{f}\n")).collect::<String>();
    if append {
        let mut existing = fs::read_to_string(path).unwrap_or_default();
        if !existing.is_empty() && !existing.ends_with('\n') {
            existing.push('\n');
        }
        fs::write(path, existing + &body)
    } else {
        fs::write(path, body)
    }
}

/// Run the assembled command with inherited stdio, returning its exit code.
pub fn run_command(argv: &[String]) -> i32 {
    let Some((program, args)) = argv.split_first() else { return 1 };
    match Command::new(program).args(args).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("rails-new-tui: failed to run {program}: {e}");
            127
        }
    }
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn encodes_with_padding() {
        assert_eq!(base64(b"rails"), "cmFpbHM=");
        assert_eq!(base64(b"ra"), "cmE=");
        assert_eq!(base64(b"rai"), "cmFp");
        assert_eq!(base64(b""), "");
    }
}
