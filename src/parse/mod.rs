//! Parsers that turn raw shell history files into a common [`Entry`] stream.

pub mod bash;
pub mod fish;
pub mod zsh;

/// Which shell a history entry came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

/// One command the user ran, normalised across shells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The full command line, exactly as typed (multi-line commands joined with `\n`).
    pub command: String,
    /// Unix timestamp in seconds, when the shell recorded one.
    pub timestamp: Option<i64>,
    pub shell: Shell,
    /// How long it ran, in seconds. Only zsh's EXTENDED_HISTORY records this.
    pub elapsed: Option<u64>,
    /// Arguments that were existing files when it ran. Only fish records these.
    pub paths: Vec<String>,
}
