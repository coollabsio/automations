//! Static checks for Docker Compose template files under `templates/compose/`.
//!
//! Checks run over *added* diff lines so findings can be posted as inline
//! review comments. Coolify-specific rules:
//!   - images must use a non-`latest` tag (or digest)
//!   - no `restart:` policy (Coolify defaults to `unless-stopped`)
//!   - no top-level `volumes:` declaration (Coolify manages volumes)
//!   - `SERVICE_FQDN_*` env vars are deprecated in favour of `SERVICE_URL_*`

use crate::checks::InlineFinding;
use crate::diff::added_lines;
use crate::github::ChangedFile;
use once_cell::sync::Lazy;
use regex::Regex;

const COMPOSE_PREFIX: &str = "templates/compose/";

static IMAGE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"^\s*image:\s*["']?([^"'#\s]+)"#).unwrap());
static RESTART_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"^\s*restart:\s*["']?([^"'#\s]+)"#).unwrap());
/// Top-level `volumes:` key (no indentation).
static TOPLEVEL_VOLUMES_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"^volumes:\s*(#.*)?$"#).unwrap());
/// A *deprecated declaration* of a Coolify magic FQDN var, as opposed to a
/// reference. Verified against all 361 real coolify templates: a declaration is
/// the **bare** `SERVICE_FQDN_NAME[_PORT]` token in **env-key position** (start
/// of the entry, optionally after a `-` list marker), while every reference is
/// prefixed with `$` or `${` (e.g. `${SERVICE_FQDN_UMAMI}`, `$SERVICE_FQDN_X`).
/// Anchoring to the line start with no `$` before the token cleanly separates
/// the two. The port is optional — a portless declaration (`SERVICE_FQDN_STRAPI`,
/// i.e. port 80) is just as deprecated. References are never flagged: declaring
/// `SERVICE_URL_*` makes Coolify generate the FQDN variant, so they keep working.
static FQDN_DECL_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\s*(?:-\s*)?(SERVICE_FQDN_[A-Z][A-Z0-9_]*)").unwrap());

pub fn check(files: &[ChangedFile]) -> Vec<InlineFinding> {
    let mut findings = Vec::new();
    for file in files {
        if !is_compose_file(&file.filename) || file.status == "removed" {
            continue;
        }
        let Some(patch) = &file.patch else { continue };
        for added in added_lines(patch) {
            findings.extend(check_line(&file.filename, &added.content, added.new_line));
        }
    }
    findings
}

fn is_compose_file(path: &str) -> bool {
    path.starts_with(COMPOSE_PREFIX) && (path.ends_with(".yml") || path.ends_with(".yaml"))
}

/// A "service PR" touches at least one Coolify service template (a compose file
/// under `templates/compose/`). The bot only handles these; other PRs are
/// ignored. Status is irrelevant — adding, editing, or removing a service all
/// count.
pub fn is_service_pr(files: &[ChangedFile]) -> bool {
    files.iter().any(|f| is_compose_file(&f.filename))
}

/// Apply all per-line compose rules to a single added line.
fn check_line(path: &str, content: &str, line: usize) -> Option<InlineFinding> {
    // `key` is a stable per-problem identity (rule + path + offending token), so
    // the same finding maps to its existing review thread across pushes even as
    // line numbers shift.
    let mk = |key: String, body: String| {
        Some(InlineFinding {
            path: path.to_string(),
            line,
            body,
            key,
        })
    };

    // Rule: images must be pinned to a non-`latest` tag (or digest).
    if let Some(cap) = IMAGE_RE.captures(content) {
        let image = &cap[1];
        if !is_pinned(image) {
            return mk(
                format!("image:{path}:{image}"),
                format!(
                    "Please pin this image to a specific version. `{image}` uses a floating tag, \
                     which might break our template if upstream image have breaking changes. Use a fixed version tag (`image:1.2.3`) or a digest \
                     (`image@sha256:…`)."
                ),
            );
        }
    }

    // Rule: do not set a restart policy — Coolify defaults to `unless-stopped`.
    if let Some(cap) = RESTART_RE.captures(content) {
        let value = &cap[1];
        return mk(
            format!("restart:{path}:{value}"),
            format!(
                "Please remove `restart: {value}` line. Coolify manages restart policy \
                 automatically (defaults to `unless-stopped`), only override it if you specifically \
                 need a different policy."
            ),
        );
    }

    // Rule: no top-level `volumes:` declaration — Coolify handles volumes.
    if TOPLEVEL_VOLUMES_RE.is_match(content) {
        return mk(
            format!("toplevel-volumes:{path}"),
            "Please remove the top-level `volumes:` declaration. Coolify manages volumes for \
             one-click services."
                .to_string(),
        );
    }

    // Rule: a SERVICE_FQDN_*_<port> *declaration* is deprecated — use
    // SERVICE_URL_*. Value references like `${SERVICE_FQDN_NAME}` are valid and
    // intentionally not matched (they have no port and aren't in key position).
    if let Some(cap) = FQDN_DECL_RE.captures(content) {
        let found = &cap[1];
        let suggested = found.replacen("SERVICE_FQDN_", "SERVICE_URL_", 1);
        return mk(
            format!("fqdn-decl:{path}:{found}"),
            format!(
                "`{found}` is a deprecated magic-variable declaration. Declare the domain with \
                 `{suggested}` instead — Coolify still generates the `SERVICE_FQDN_*` value from it, \
                 so existing `${{SERVICE_FQDN_…}}` references keep working."
            ),
        );
    }

    None
}

/// Pinned = a `@sha256:` digest or any non-`latest` tag.
fn is_pinned(image: &str) -> bool {
    if image.contains("@sha256:") {
        return true;
    }
    let last_segment = image.rsplit('/').next().unwrap_or(image);
    match last_segment.split_once(':') {
        Some((_, tag)) => !tag.is_empty() && tag != "latest",
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body_of(content: &str) -> Option<String> {
        check_line("templates/compose/x.yml", content, 1).map(|f| f.body)
    }

    #[test]
    fn unpinned_images_flagged() {
        assert!(!is_pinned("nginx"));
        assert!(!is_pinned("nginx:latest"));
        assert!(!is_pinned("ghcr.io/org/app"));
    }

    #[test]
    fn pinned_images_pass() {
        assert!(is_pinned("nginx:1.27.0"));
        assert!(is_pinned("ghcr.io/org/app:v2"));
        assert!(is_pinned("nginx@sha256:abc"));
        assert!(is_pinned("registry:5000/app:1.0"));
    }

    #[test]
    fn restart_flagged() {
        assert!(body_of("    restart: unless-stopped").unwrap().contains("restart"));
        assert!(body_of("    restart: always").is_some());
    }

    #[test]
    fn toplevel_volumes_flagged() {
        assert!(body_of("volumes:").is_some());
        // service-level (indented) volumes are not flagged by this rule
        assert!(body_of("    volumes:").is_none());
    }

    #[test]
    fn fqdn_declaration_flagged() {
        // Declaration with a port, in key position — the deprecated form.
        let b = body_of("      - SERVICE_FQDN_UMAMI_3000").unwrap();
        assert!(b.contains("SERVICE_URL_UMAMI_3000"));
        // With a value after `=`, still a declaration.
        assert!(body_of("      - SERVICE_FQDN_APP_8080=/api").is_some());
        // Map (key: value) form.
        assert!(body_of("      SERVICE_FQDN_APP_8080: \"\"").is_some());
        // Multi-part name with its own digits, then the port.
        assert!(body_of("      - SERVICE_FQDN_S3_GATEWAY_9000").is_some());
    }

    #[test]
    fn fqdn_value_reference_not_flagged() {
        // The valid case: referencing the generated FQDN as a value. No port,
        // not in key position — must NOT be flagged.
        assert!(body_of("      - SOME_NAME=${SERVICE_FQDN_UMAMI}").is_none());
        assert!(body_of("      - DOMAIN_NAME=$SERVICE_FQDN_APPWRITE").is_none());
        // Even a reference that happens to include a port is a value, not a decl.
        assert!(body_of("      - DOMAIN=${SERVICE_FQDN_UMAMI_3000}").is_none());
        // Appwrite-style references with a default-expansion prefix.
        assert!(body_of("      - _APP_DOMAIN=${_APP_DOMAIN:-$SERVICE_FQDN_APPWRITE}").is_none());
        assert!(body_of("      - _APP_DOMAIN_SITES=${_APP_DOMAIN_SITES:-sites.$SERVICE_FQDN_APPWRITE}").is_none());
        assert!(body_of("      - HOSTS=['$SERVICE_FQDN_STRAPI']").is_none());
    }

    #[test]
    fn portless_fqdn_declaration_flagged() {
        // Real template `redmine`/`strapi`: a portless declaration (= port 80)
        // is still the deprecated form and must be flagged.
        let b = body_of("      - SERVICE_FQDN_STRAPI").unwrap();
        assert!(b.contains("SERVICE_URL_STRAPI"), "got: {b}");
    }

    #[test]
    fn good_lines_pass() {
        assert!(body_of("    image: postgres:16").is_none());
        assert!(body_of("      - SERVICE_URL_UMAMI_3000").is_none());
    }

    fn file(name: &str) -> ChangedFile {
        ChangedFile { filename: name.to_string(), status: "modified".to_string(), patch: None }
    }

    #[test]
    fn service_pr_detection() {
        // Touches a service template → service PR (any status/extension).
        assert!(is_service_pr(&[file("templates/compose/redmine.yaml")]));
        assert!(is_service_pr(&[file("README.md"), file("templates/compose/new.yml")]));
        let removed = ChangedFile {
            filename: "templates/compose/old.yaml".into(),
            status: "removed".into(),
            patch: None,
        };
        assert!(is_service_pr(&[removed]));

        // No service template touched → not a service PR.
        assert!(!is_service_pr(&[file("README.md"), file("src/main.rs")]));
        assert!(!is_service_pr(&[file("templates/compose/notes.txt")]));
        assert!(!is_service_pr(&[]));
    }
}
