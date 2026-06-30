use anyhow::{Context, Result, bail};
use jsonwebtoken::EncodingKey;
use secrecy::SecretString;

/// Runtime configuration, loaded from environment variables.
#[derive(Clone)]
pub struct Config {
    /// GitHub App ID (numeric).
    pub app_id: u64,
    /// Parsed RSA signing key for the GitHub App (validated at startup).
    pub encoding_key: EncodingKey,
    /// Webhook secret used to verify `X-Hub-Signature-256`.
    pub webhook_secret: SecretString,
    /// GitHub usernames to request a review from once a PR's requested changes
    /// are all implemented. Empty disables the hand-off ping (label still removed).
    pub service_maintainers: Vec<String>,
    /// The only branch contributors may target. PRs from non-maintainers against
    /// any other branch are closed. Default `next`.
    pub allowed_target_branch: String,
    /// GitHub `author_association` values treated as maintainers (write access):
    /// their PRs bypass checks/target-branch rules and only they may issue
    /// `!mergecop` commands. Uppercased. Default `OWNER, MEMBER`.
    pub maintainer_associations: Vec<String>,
    /// Whether the PR reviewer is active. Toggle with `PR_REVIEWER_ENABLED`
    /// (default `true`).
    pub pr_reviewer_enabled: bool,
    /// Duplicate-issue detection config. `None` when disabled. Enable with
    /// `ISSUE_DUP_FINDER_ENABLED=true` (default off). The corpus is always the
    /// monitored repo's own issues — no external source repo.
    pub dup: Option<DupConfig>,
    /// Optional CI check name (or substring) that must finish before the bot
    /// reviews a newly opened PR — e.g. a spam/AI quality gate that may close the
    /// PR. `None` disables gating (set `PR_GATE_CHECK` to enable).
    pub pr_gate_check: Option<String>,
}

/// Configuration for the duplicate-issue finder. Present only when enabled.
/// The corpus is always the monitored repo's own open + closed issues.
#[derive(Clone)]
pub struct DupConfig {
    /// Model2Vec model id (HF) or local path. Default `minishlab/potion-base-2M`.
    pub model: String,
    /// Cosine similarity at/above which two issues are flagged as duplicates.
    pub threshold: f32,
    /// Weight (0.0–1.0) of the title-only similarity in the blended score; the
    /// remainder weights full title+body similarity. Higher → titles dominate
    /// (sharper precision), lower → bodies matter more (more recall).
    pub title_weight: f32,
    /// Maximum number of candidate duplicates to list in a comment.
    pub top_k: usize,
    /// On startup, look back this many hours for issues opened during downtime
    /// that we never commented on. `0` disables catch-up.
    pub catchup_hours: u64,
}

impl DupConfig {
    /// Build the dup config when `ISSUE_DUP_FINDER_ENABLED` is set; else `None`.
    /// Defaults to disabled.
    fn from_env() -> Result<Option<Self>> {
        if !parse_bool_env("ISSUE_DUP_FINDER_ENABLED", false) {
            return Ok(None);
        }

        // potion-base-2M keeps the running server at ~40MB RSS (vs ~84MB for
        // 8M) — under the hard 50MB ceiling — while discriminating paraphrases
        // just as well in practice (dim 64 concentrates the signal).
        let model = std::env::var("DUP_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "minishlab/potion-base-2M".to_string());

        // Scoring decenters each vector against the corpus mean (see
        // embed::center), which removes the shared-boilerplate component that
        // otherwise pins raw cosine near ~0.8 for unrelated real issues. After
        // centering, unrelated issues fall toward ~0 and true duplicates stand
        // out; recalibrate per-repo with the `dup-test` subcommand (lower →
        // more recall). 0.45 is a starting point, not a measured optimum.
        let threshold = parse_env_or("DUP_THRESHOLD", 0.45f32)?;
        // Blend title-only and full-text similarity. Real issues share a
        // templated body, so the title (short, distinctive) is the cleaner
        // signal; 0.5 weights the two equally. Clamped to [0, 1].
        let title_weight = parse_env_or("DUP_TITLE_WEIGHT", 0.5f32)?.clamp(0.0, 1.0);
        let top_k = parse_env_or("DUP_TOP_K", 5usize)?;
        let catchup_hours = parse_env_or("DUP_CATCHUP_HOURS", 4u64)?;

        Ok(Some(Self {
            model,
            threshold,
            title_weight,
            top_k,
            catchup_hours,
        }))
    }
}

/// Parse a boolean env var. Accepts `true/1/yes/on` (case-insensitive) as true,
/// anything else as false; unset/empty → `default`.
fn parse_bool_env(key: &str, default: bool) -> bool {
    match std::env::var(key).ok().map(|s| s.trim().to_lowercase()) {
        Some(v) if !v.is_empty() => matches!(v.as_str(), "true" | "1" | "yes" | "on"),
        _ => default,
    }
}

/// Parse an optional env var into `T`, falling back to `default` when unset/empty.
fn parse_env_or<T>(key: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match std::env::var(key).ok().filter(|s| !s.trim().is_empty()) {
        None => Ok(default),
        Some(v) => v
            .trim()
            .parse()
            .map_err(|e| anyhow::anyhow!("{key} must be a valid number: {e}")),
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let app_id = std::env::var("GITHUB_APP_ID")
            .context("GITHUB_APP_ID is required")?
            .parse()
            .context("GITHUB_APP_ID must be a number")?;

        // Accept the key inline (GITHUB_APP_PRIVATE_KEY) or via a file path
        // (GITHUB_APP_PRIVATE_KEY_PATH) for container secret mounts. The inline
        // var wins when both are set, so log which source we actually used —
        // otherwise a stale inline var silently shadows a freshly mounted file.
        let (raw_key, source) = match std::env::var("GITHUB_APP_PRIVATE_KEY") {
            Ok(pem) => (pem, "GITHUB_APP_PRIVATE_KEY (inline env var)".to_string()),
            Err(_) => {
                let path = std::env::var("GITHUB_APP_PRIVATE_KEY_PATH").context(
                    "either GITHUB_APP_PRIVATE_KEY or GITHUB_APP_PRIVATE_KEY_PATH is required",
                )?;
                let pem = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading private key from {path}"))?;
                (pem, format!("GITHUB_APP_PRIVATE_KEY_PATH file ({path})"))
            }
        };
        tracing::info!("loading GitHub App private key from {source}");
        let encoding_key =
            parse_key(&raw_key).with_context(|| format!("private key source: {source}"))?;

        let webhook_secret =
            std::env::var("GITHUB_WEBHOOK_SECRET").context("GITHUB_WEBHOOK_SECRET is required")?;

        let service_maintainers = std::env::var("SERVICE_MAINTAINERS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().trim_start_matches('@').to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let allowed_target_branch = std::env::var("ALLOWED_TARGET_BRANCH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "next".to_string());

        // GitHub author_association values that count as maintainers. Uppercased
        // so comparison against GitHub's (always-uppercase) values is exact.
        let maintainer_associations = std::env::var("MAINTAINER_ASSOCIATIONS")
            .ok()
            .map(|s| {
                s.split(',')
                    .map(|a| a.trim().to_uppercase())
                    .filter(|a| !a.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| ["OWNER", "MEMBER"].iter().map(|s| s.to_string()).collect());

        let pr_reviewer_enabled = parse_bool_env("PR_REVIEWER_ENABLED", true);
        let dup = DupConfig::from_env()?;

        // Optional: name (or substring) of a CI check that gates PR review — e.g.
        // a spam/AI quality workflow that closes bad PRs. When set, the bot waits
        // for this check to finish on a newly opened PR before reviewing, so it
        // never spends effort on a PR that's about to be auto-closed.
        let pr_gate_check = std::env::var("PR_GATE_CHECK")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            app_id,
            encoding_key,
            webhook_secret: webhook_secret.into(),
            service_maintainers,
            allowed_target_branch,
            maintainer_associations,
            pr_reviewer_enabled,
            dup,
            pr_gate_check,
        })
    }
}

/// Parse and validate the GitHub App RSA private key, normalizing common
/// mangling (CRLF, stray quotes, escaped newlines) and giving an actionable
/// error when the file is genuinely corrupt.
fn parse_key(raw: &str) -> Result<EncodingKey> {
    let key = normalize_pem(raw);
    let key = key.as_str();

    if !key.starts_with("-----BEGIN") {
        bail!(
            "GitHub App private key does not look like PEM (expected a line starting with \
             `-----BEGIN RSA PRIVATE KEY-----`). Got a first line of: {:?}. If using the inline \
             env var, ensure newlines are preserved; the file-path method avoids this.",
            key.lines().next().unwrap_or("")
        );
    }

    if key.contains("BEGIN PRIVATE KEY") {
        bail!(
            "This key is PKCS#8 (`-----BEGIN PRIVATE KEY-----`). GitHub App keys are PKCS#1. \
             Convert it with: openssl rsa -in key.pem -out key-pkcs1.pem"
        );
    }

    EncodingKey::from_rsa_pem(key.as_bytes()).map_err(|e| {
        // We've confirmed the markers are present and it's PKCS#1, so a parse
        // failure here means the base64 body is corrupt or truncated — not a
        // format mismatch the user can fix by converting. Pinpoint the defect.
        anyhow::anyhow!(
            "the GitHub App private key has the right PEM markers but its body could not be \
             parsed ({e}). {}. Re-download the key from the GitHub App settings and mount the \
             file unchanged; verify with `openssl rsa -in <key>.pem -check -noout` (prints `RSA \
             key ok`).",
            diagnose_body(key)
        )
    })
}

/// Inspect the base64 body between the PEM markers and describe the concrete
/// defect, so a misconfigured deployment is diagnosable from one log line
/// without server access. Returns a human-readable sentence (no trailing dot).
fn diagnose_body(key: &str) -> String {
    use base64::Engine;

    let body: String = key
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .flat_map(|l| l.chars())
        .filter(|c| !c.is_whitespace())
        .collect();

    if body.is_empty() {
        return "the PEM body is empty (only the BEGIN/END markers are present)".to_string();
    }

    // Any character outside the base64 alphabet means the body was corrupted
    // (e.g. escape artifacts leaked in, or non-key text). Show it in context so
    // the exact mangling (e.g. `\r`, a stray quote) is identifiable from a log.
    let is_b64 = |c: char| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=';
    let chars: Vec<char> = body.chars().collect();
    if let Some(pos) = chars.iter().position(|c| !is_b64(*c)) {
        let start = pos.saturating_sub(8);
        let end = (pos + 9).min(chars.len());
        let snippet: String = chars[start..end]
            .iter()
            .map(|&c| if is_b64(c) || c == ' ' { c } else { '·' })
            .collect();
        return format!(
            "the body contains a non-base64 character {:?} near …{}… (body length {} chars; \
             likely an escape sequence or stray punctuation that leaked into the key)",
            chars[pos], snippet, chars.len()
        );
    }

    match base64::engine::general_purpose::STANDARD.decode(body.as_bytes()) {
        Err(e) => format!("the base64 body failed to decode ({e})"),
        Ok(der) => {
            // A PKCS#1 RSAPrivateKey is a DER SEQUENCE: it must start with 0x30.
            // A complete 2048-bit key is ~1190 DER bytes; far less is truncated.
            if der.first() != Some(&0x30) {
                format!(
                    "the decoded body is not a DER SEQUENCE (first byte 0x{:02x}, expected 0x30) \
                     — this is not an RSA private key",
                    der.first().copied().unwrap_or(0)
                )
            } else if der.len() < 600 {
                format!(
                    "the decoded key is only {} bytes — it is truncated (a 2048-bit key is ~1190 \
                     bytes)",
                    der.len()
                )
            } else {
                format!(
                    "the base64 decodes to {} bytes but the ASN.1 structure is malformed",
                    der.len()
                )
            }
        }
    }
}

/// Normalize PEM text from any source so the strict `pem` parser accepts keys
/// that survived lenient tooling. Repairs, in order: surrounding
/// whitespace/quotes, CRLF, escaped `\n`, "smart punctuation" that turned the
/// marker hyphens into Unicode dashes, and any non-canonical dash count in the
/// `-----BEGIN/END …-----` lines. All of these are no-ops for a pristine key.
fn normalize_pem(raw: &str) -> String {
    // Match a whole escaped line ending so a `\r\n` pair collapses to ONE
    // newline (not two): an optional escaped CR run, then an escaped LF run;
    // or a lone escaped CR; or an escaped tab. `\\+` tolerates double-escaping.
    static ESCAPED_EOL: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
        regex::Regex::new(r"(?:\\+r)?\\+n|\\+r|\\+t").expect("valid regex")
    });

    let cleaned = raw
        .trim()
        .trim_matches('"')
        .trim()
        // Real line endings first.
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    // Collapse escaped line endings. A backslash never legitimately appears in
    // a PEM, so any run of one-or-more backslashes before n/r/t is an escape
    // artifact — `\n`, the double-escaped `\\n`, etc. Matching the whole run
    // avoids leaving a stray backslash that corrupts the base64 body. `\t`
    // drops entirely (tabs aren't valid in the body); `\n`/`\r` become newlines.
    let cleaned = ESCAPED_EOL.replace_all(&cleaned, |c: &regex::Captures| {
        if c[0].ends_with('t') { "" } else { "\n" }
    });

    // Map dash look-alikes (em/en dash, horizontal bar, minus sign) that
    // autocorrect substitutes for the marker hyphens back to ASCII '-'.
    let cleaned =
        cleaned.replace(['\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}'], "-");

    // Rewrite each marker line to the canonical five-hyphen form, tolerating any
    // dash count (e.g. `--END …--` left over from em-dash substitution).
    cleaned
        .lines()
        .map(|line| {
            let inner = line.trim().trim_matches('-').trim();
            if inner.starts_with("BEGIN ") || inner.starts_with("END ") {
                format!("-----{inner}-----")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    // A throwaway 2048-bit PKCS#1 key generated solely for these tests.
    const PKCS1: &str = "-----BEGIN RSA PRIVATE KEY-----\n\
        MIIEpAIBAAKCAQEA0000000000000000000000000000000000000000000000000\n\
        -----END RSA PRIVATE KEY-----";

    #[test]
    fn normalize_restores_escaped_newlines() {
        let mangled = PKCS1.replace('\n', "\\n");
        assert_eq!(normalize_pem(&mangled), PKCS1);
    }

    #[test]
    fn normalize_repairs_em_dash_markers() {
        // Autocorrect turned the END marker's hyphens into em-dashes.
        let mangled = PKCS1.replace("-----END RSA PRIVATE KEY-----", "-----END RSA PRIVATE KEY\u{2014}\u{2014}");
        assert_eq!(normalize_pem(&mangled), PKCS1);
    }

    #[test]
    fn normalize_repairs_escaped_crlf() {
        // Windows newlines that were themselves escaped: literal `\r\n`. This is
        // the case that left stray backslashes in the base64 body.
        let mangled = PKCS1.replace('\n', "\\r\\n");
        assert_eq!(normalize_pem(&mangled), PKCS1);
        // Real CRLF line endings (not escaped) also normalize cleanly.
        let crlf = PKCS1.replace('\n', "\r\n");
        assert_eq!(normalize_pem(&crlf), PKCS1);
    }

    #[test]
    fn normalize_repairs_double_escaped_newlines() {
        // Two layers of escaping leave `\\n` (backslash-backslash-n), which a
        // single un-escape would reduce to a stray backslash in the body.
        let mangled = PKCS1.replace('\n', "\\\\n");
        assert_eq!(normalize_pem(&mangled), PKCS1);
        // Double-escaped CRLF too.
        let crlf = PKCS1.replace('\n', "\\\\r\\\\n");
        assert_eq!(normalize_pem(&crlf), PKCS1);
    }

    #[test]
    fn normalize_strips_quotes_and_crlf() {
        let mangled = format!("\"{}\"", PKCS1.replace('\n', "\r\n"));
        assert_eq!(normalize_pem(&mangled), PKCS1);
    }

    fn parse_err(input: &str) -> String {
        match parse_key(input) {
            Ok(_) => panic!("expected parse_key to fail"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn parse_rejects_pkcs8_with_guidance() {
        let pkcs8 = "-----BEGIN PRIVATE KEY-----\nMIIBVg==\n-----END PRIVATE KEY-----";
        assert!(parse_err(pkcs8).contains("PKCS#8"));
    }

    #[test]
    fn parse_corrupt_body_gives_actionable_error() {
        assert!(parse_err(PKCS1).contains("openssl rsa"));
    }

    #[test]
    fn diagnose_flags_truncated_key() {
        // Short valid base64 that decodes to a DER SEQUENCE but is too small.
        let short = "-----BEGIN RSA PRIVATE KEY-----\nMBk= \n-----END RSA PRIVATE KEY-----";
        let msg = diagnose_body(short);
        assert!(msg.contains("truncated") || msg.contains("not a DER SEQUENCE"), "got: {msg}");
    }

    #[test]
    fn diagnose_flags_non_base64_char() {
        let bad = "-----BEGIN RSA PRIVATE KEY-----\nMII$AAA\n-----END RSA PRIVATE KEY-----";
        assert!(diagnose_body(bad).contains("non-base64"));
    }

    #[test]
    fn diagnose_flags_empty_body() {
        let empty = "-----BEGIN RSA PRIVATE KEY-----\n-----END RSA PRIVATE KEY-----";
        assert!(diagnose_body(empty).contains("empty"));
    }
}
