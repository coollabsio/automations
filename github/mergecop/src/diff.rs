//! Minimal unified-diff parser.
//!
//! We only care about lines *added* by the PR (lines starting with `+` in the
//! patch), because GitHub review comments can only target lines that are part
//! of the diff. For each added line we record its line number in the new
//! version of the file so it can be used directly as a review-comment anchor.

/// An added line in a file's diff, with its line number in the new file.
#[derive(Debug, Clone)]
pub struct AddedLine {
    pub new_line: usize,
    pub content: String,
}

/// Parse a unified-diff `patch` into the list of added lines.
pub fn added_lines(patch: &str) -> Vec<AddedLine> {
    let mut out = Vec::new();
    let mut new_line = 0usize;

    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("@@") {
            // Hunk header: @@ -a,b +c,d @@ ... ; we want `c`.
            if let Some(plus) = rest.split('+').nth(1) {
                let start = plus
                    .split([',', ' '])
                    .next()
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(1);
                new_line = start;
            }
            continue;
        }

        match line.as_bytes().first() {
            Some(b'+') => {
                out.push(AddedLine {
                    new_line,
                    content: line[1..].to_string(),
                });
                new_line += 1;
            }
            Some(b'-') => { /* removed line: does not advance new-file counter */ }
            Some(b'\\') => { /* "\ No newline at end of file" */ }
            _ => {
                // Context line (or empty) advances the new-file counter.
                new_line += 1;
            }
        }
    }

    out
}
