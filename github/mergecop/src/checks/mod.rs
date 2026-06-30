pub mod compose;
pub mod description;
pub mod generated;

/// An inline review comment anchored to a specific line of a changed file.
#[derive(Debug, Clone)]
pub struct InlineFinding {
    pub path: String,
    pub line: usize,
    pub body: String,
    /// Stable identity for this finding, independent of line number, so the
    /// same problem can be matched to its existing review thread across pushes
    /// (`{rule}:{path}:{token}`). Used for dedup and auto-resolve.
    pub key: String,
}
