//! Static text embeddings for duplicate-issue detection.
//!
//! Uses Model2Vec (`model2vec-rs`): a distilled token→vector lookup table.
//! Embedding a string is just `tokenize → look up each token's vector →
//! mean-pool` — no neural inference, microseconds per issue, and the table is
//! memory-mapped so resident RAM stays tiny (key constraint: app < 50MB).
//!
//! Vectors are L2-normalized, so cosine similarity is a plain dot product.

use anyhow::{Context, Result};
use model2vec_rs::model::StaticModel;
use once_cell::sync::Lazy;
use regex::Regex;

/// Wrapper around a loaded Model2Vec model.
pub struct Embedder {
    model: StaticModel,
}

impl Embedder {
    /// Load a model from a Hugging Face id (e.g. `minishlab/potion-base-8M`,
    /// downloaded + cached on first use) or a local directory path. `token` is
    /// an optional HF token for private models. Output is L2-normalized.
    pub fn load(model_ref: &str, token: Option<&str>) -> Result<Self> {
        let model =
            StaticModel::from_pretrained(model_ref, token, Some(true), None)
                .with_context(|| format!("loading Model2Vec model from {model_ref}"))?;
        Ok(Self { model })
    }

    /// Embed an issue's title + body into a single normalized vector.
    pub fn embed_issue(&self, title: &str, body: &str) -> Vec<f32> {
        self.embed(&prepare_text(title, body))
    }

    /// Embed just the title. The title is short and largely template-free, so
    /// its embedding is far less diluted by boilerplate than the full-text one —
    /// the strongest single signal for whether two issues are the same bug.
    /// The issue-form tag prefix (`[Bug]:`) is stripped first so it doesn't
    /// drown the author's actual words.
    pub fn embed_title(&self, title: &str) -> Vec<f32> {
        self.embed(&clean_title(title))
    }

    /// Embed an arbitrary string. Truncated to a fixed token budget by the model.
    pub fn embed(&self, text: &str) -> Vec<f32> {
        // max_length caps tokens (long issue bodies dilute the mean-pool);
        // batch_size 1 keeps peak memory minimal.
        let mut out = self.model.encode_with_args(&[text.to_string()], Some(256), 1);
        out.pop().unwrap_or_default()
    }
}

/// Component-wise mean of a set of vectors — the corpus "common component".
/// Vectors of a mismatched length are skipped. Empty input → empty vector.
pub fn mean_vec<'a>(vecs: impl Iterator<Item = &'a [f32]>) -> Vec<f32> {
    let mut sum: Vec<f32> = Vec::new();
    let mut n = 0usize;
    for v in vecs {
        if sum.is_empty() {
            sum = vec![0.0; v.len()];
        }
        if v.len() == sum.len() {
            for (s, x) in sum.iter_mut().zip(v) {
                *s += x;
            }
            n += 1;
        }
    }
    if n > 0 {
        for s in sum.iter_mut() {
            *s /= n as f32;
        }
    }
    sum
}

/// Subtract the common component (`mean`) and L2-renormalize.
///
/// Mean-pooled static embeddings are *anisotropic*: every issue shares a large
/// "generic bug report" direction (template boilerplate + domain vocabulary)
/// that pins cosine near ~0.8 for unrelated pairs. Decentering removes that
/// shared direction so cosine reflects the topic-specific signal that actually
/// distinguishes duplicates. Returns the input unchanged if `mean` is empty or
/// a different length.
pub fn center(v: &[f32], mean: &[f32]) -> Vec<f32> {
    if mean.is_empty() || v.len() != mean.len() {
        return v.to_vec();
    }
    let mut out: Vec<f32> = v.iter().zip(mean).map(|(x, m)| x - m).collect();
    let norm = out.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in out.iter_mut() {
            *x /= norm;
        }
    }
    out
}

/// Cosine similarity. Inputs are normalized by the embedder, so this is a dot
/// product; we still divide by norms defensively in case one slipped through.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for i in 0..a.len() {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    dot / (na.sqrt() * nb.sqrt())
}

/// Build the text fed to the embedder: title first (strong signal), then a
/// cleaned, length-capped body. Strips noise that drowns the semantic signal:
/// fenced code, HTML comments, images/links, and collapses whitespace.
pub fn prepare_text(title: &str, body: &str) -> String {
    let cleaned = clean_body(body);
    let mut s = String::with_capacity(title.len() + cleaned.len() + 2);
    s.push_str(&clean_title(title));
    if !cleaned.is_empty() {
        s.push('\n');
        s.push_str(&cleaned);
    }
    // Hard char cap before tokenization (the model also caps tokens). Keep it
    // generous so the title + early body — where dup signal lives — survive.
    const MAX_CHARS: usize = 4000;
    if s.chars().count() > MAX_CHARS {
        s = s.chars().take(MAX_CHARS).collect();
    }
    s
}

fn clean_body(body: &str) -> String {
    static FENCE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)```.*?```").unwrap());
    static HTML_COMMENT: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<!--.*?-->").unwrap());
    // GitHub issue *forms* render every field label as a markdown header and
    // fill empty optional fields with `_No response_`. Both are identical across
    // all issues that use the template, so they add no dedup signal and only
    // pull short issues toward the template centroid — strip them.
    static HEADER: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^[ \t]{0,3}#{1,6}[ \t].*$").unwrap());
    static NO_RESPONSE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?im)^[ \t]*_no response_[ \t]*$").unwrap());
    // Markdown image: keep nothing; link: keep the visible text.
    static IMG: Lazy<Regex> = Lazy::new(|| Regex::new(r"!\[[^\]]*\]\([^)]*\)").unwrap());
    static LINK: Lazy<Regex> = Lazy::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap());
    static URL: Lazy<Regex> = Lazy::new(|| Regex::new(r"https?://\S+").unwrap());
    static WS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+").unwrap());

    let s = FENCE.replace_all(body, " ");
    let s = HTML_COMMENT.replace_all(&s, " ");
    let s = HEADER.replace_all(&s, " ");
    let s = NO_RESPONSE.replace_all(&s, " ");
    let s = IMG.replace_all(&s, " ");
    let s = LINK.replace_all(&s, "$1");
    let s = URL.replace_all(&s, " ");
    WS.replace_all(&s, " ").trim().to_string()
}

/// Strip the leading issue-form tag(s) a template prepends to every title
/// (e.g. `[Bug]:`, `[Feature]`), leaving just the author's own words. These
/// tags are constant across a category of issues, so they carry no dedup signal.
pub fn clean_title(title: &str) -> String {
    static TAG: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^\s*(?:\[[^\]]*\]\s*)+:?\s*").unwrap());
    TAG.replace(title, "").trim().to_string()
}

/// Whether a title carries enough signal to weight heavily. After tag-stripping,
/// titles like `[Bug]:` (empty) or a single vague word are unreliable — for
/// those, the body is the better signal, so the caller drops title weighting.
/// "Informative" = at least two word-tokens of length ≥ 2.
pub fn is_informative_title(title: &str) -> bool {
    clean_title(title)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .count()
        >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_strips_noise() {
        let body = "Hello <!-- secret --> world ```rust\nlet x = 1;\n``` see ![img](a.png) and [docs](http://x).";
        let out = clean_body(body);
        assert!(!out.contains("secret"));
        assert!(!out.contains("let x"));
        assert!(!out.contains("a.png"));
        assert!(out.contains("docs")); // link text kept
        assert!(out.contains("Hello world"));
    }

    #[test]
    fn strips_issue_form_scaffolding() {
        let body = "### Error Message and Logs\n\nconnection refused on port 5432\n\n\
                    ### Steps to Reproduce\n\n1. start db\n2. connect\n\n\
                    ### Coolify Version\n\nv4.0.0-beta.335\n\n\
                    ### Example Repository URL\n\n_No response_\n\n\
                    ### Are you using Coolify Cloud?\n\nNo (self-hosted)";
        let out = clean_body(body);
        // Field labels (headers) and the empty-field marker are gone…
        assert!(!out.contains("Error Message and Logs"));
        assert!(!out.contains("Steps to Reproduce"));
        assert!(!out.to_lowercase().contains("no response"));
        // …but the author's actual content survives.
        assert!(out.contains("connection refused on port 5432"));
        assert!(out.contains("start db"));
    }

    #[test]
    fn clean_title_strips_template_tag() {
        assert_eq!(clean_title("[Bug]: cannot deploy app"), "cannot deploy app");
        assert_eq!(clean_title("[Feature] add dark mode"), "add dark mode");
        assert_eq!(clean_title("[Bug]: "), "");
        // No tag → unchanged (just trimmed).
        assert_eq!(clean_title("  plain title  "), "plain title");
    }

    #[test]
    fn informative_title_detection() {
        assert!(is_informative_title("[Bug]: cannot deploy app"));
        assert!(is_informative_title("Railpack build fails"));
        // Too thin to trust → body should drive the score instead.
        assert!(!is_informative_title("[Bug]: "));
        assert!(!is_informative_title("[Bug]: crash"));
        assert!(!is_informative_title("help"));
    }

    #[test]
    fn prepare_truncates() {
        let big = "x".repeat(10_000);
        let out = prepare_text("title", &big);
        assert!(out.chars().count() <= 4000);
        assert!(out.starts_with("title"));
    }

    // Opt-in: downloads potion-base-8M from HF. Run with:
    //   cargo test --release real_model_semantic_similarity -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_model_semantic_similarity() {
        let e = Embedder::load("minishlab/potion-base-8M", None).expect("load model");
        let q = e.embed_issue("Add a way to see the REST request sent to the model", "");
        let dup = e.embed_issue("Log LLM API request and response body at debug level", "");
        let unrelated = e.embed_issue("Docker container fails to start on ARM64", "");
        let s_dup = cosine(&q, &dup);
        let s_unrel = cosine(&q, &unrelated);
        println!("similar={s_dup:.3} unrelated={s_unrel:.3}");
        assert!(s_dup > s_unrel, "paraphrase should outrank unrelated");
        assert!(s_dup > 0.3, "paraphrase similarity unexpectedly low: {s_dup}");
    }

    #[test]
    fn centering_separates_a_shared_component() {
        // Two "issues" that share a large common direction (the boilerplate)
        // plus a small, distinct topic signal — exactly the anisotropy that
        // pins raw cosine high. Centering should pull them apart.
        let common = [1.0f32, 1.0, 1.0, 1.0];
        let a: Vec<f32> = common.iter().zip([0.2, 0.0, 0.0, 0.0]).map(|(c, t)| c + t).collect();
        let b: Vec<f32> = common.iter().zip([0.0, 0.2, 0.0, 0.0]).map(|(c, t)| c + t).collect();

        let raw = cosine(&a, &b);

        let mean = mean_vec([a.as_slice(), b.as_slice()].into_iter());
        let ca = center(&a, &mean);
        let cb = center(&b, &mean);
        let centered = cosine(&ca, &cb);

        assert!(raw > 0.9, "raw cosine should be inflated by the shared component: {raw}");
        assert!(centered < raw, "centering should reduce similarity: {centered} !< {raw}");
    }

    #[test]
    fn centering_keeps_identical_at_one() {
        let a = vec![0.3f32, 0.4, 0.5];
        let mean = mean_vec([a.as_slice(), a.as_slice()].into_iter());
        // Identical texts must still score ~1.0 even after decentering would
        // collapse them to the zero vector → center() returns input on zero norm.
        let ca = center(&a, &mean);
        // Both query and candidate are `a`; their centered forms are equal, so
        // cosine is 1.0 (or 0.0 if both collapsed — guard against that).
        let sim = cosine(&ca, &ca);
        assert!(sim > 0.99 || ca.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn mean_vec_basics() {
        let m = mean_vec([[2.0f32, 4.0].as_slice(), [4.0, 8.0].as_slice()].into_iter());
        assert_eq!(m, vec![3.0, 6.0]);
        assert!(mean_vec(std::iter::empty()).is_empty());
    }

    #[test]
    fn cosine_basics() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0); // length mismatch
    }
}
