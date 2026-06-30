//! Duplicate-issue detection: embed a new issue and rank it against its repo's
//! open + closed issue corpus by cosine similarity.

use anyhow::Result;

use crate::config::DupConfig;
use crate::db::Db;
use crate::embed::{self, Embedder};

/// A candidate duplicate found in the corpus.
#[derive(Debug, Clone)]
pub struct DupMatch {
    pub number: u64,
    pub title: String,
    pub score: f32,
    /// Whether the matched issue is open. Closed matches are still reported (the
    /// bug may already be fixed) but labelled so the reader knows.
    pub is_open: bool,
}

/// Result of a duplicate search: the top matches plus corpus-level stats shown
/// in the comment footer.
#[derive(Debug, Clone)]
pub struct DupOutcome {
    /// Top-K matches at or above the threshold, highest score first.
    pub matches: Vec<DupMatch>,
    /// How many issues (open + closed) the query was compared against.
    pub corpus_size: usize,
    /// How many candidates scored at/above the threshold (may exceed
    /// `matches.len()`, which is capped at `top_k`).
    pub total_above_threshold: usize,
}

/// Holds the loaded embedding model plus tuned thresholds. Built once at startup
/// and shared (the model table is memory-mapped, so this is cheap to keep).
pub struct DupEngine {
    embedder: Embedder,
    pub cfg: DupConfig,
}

impl DupEngine {
    pub fn new(cfg: DupConfig) -> Result<Self> {
        // The model is a local path (baked into the image) or a public HF id —
        // no auth token needed.
        let embedder = Embedder::load(&cfg.model, None)?;
        Ok(Self { embedder, cfg })
    }

    /// Expose the embedder for backfill (embedding the corpus).
    pub fn embedder(&self) -> &Embedder {
        &self.embedder
    }

    /// Score the query against every open issue in the corpus, sorted by
    /// similarity (highest first) — no threshold or top-K applied. `exclude`
    /// drops a number from the results (the issue itself, when the corpus and
    /// the monitored repo are the same). Shared by `find_by_vec` (live path) and
    /// the `dup-test` calibration tool so both see identical scores.
    pub fn score_all(
        &self,
        db: &Db,
        corpus_key: &str,
        query: &[f32],
        query_title: &[f32],
        query_title_informative: bool,
        exclude: Option<u64>,
    ) -> Result<Vec<DupMatch>> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        // Compare against open *and* closed issues — a closed match may already
        // be fixed, which is useful to know.
        let candidates = db.load_corpus_vecs(corpus_key)?;
        if candidates.is_empty() {
            return Ok(Vec::new());
        }

        // Decenter against the corpus mean so cosine reflects topic, not the
        // shared "generic bug report" boilerplate direction (see embed::center).
        // Compute a mean per space; the title mean ignores rows lacking a title
        // vector (pre-migration), which fall back to the full-text score.
        let full_mean = embed::mean_vec(candidates.iter().map(|c| c.vec.as_slice()));
        let title_mean = embed::mean_vec(
            candidates
                .iter()
                .filter(|c| !c.title_vec.is_empty())
                .map(|c| c.title_vec.as_slice()),
        );
        let q_full = embed::center(query, &full_mean);
        let q_title = embed::center(query_title, &title_mean);

        let mut scored: Vec<DupMatch> = candidates
            .into_iter()
            .filter(|c| Some(c.number) != exclude)
            .map(|c| {
                // Only trust the title signal when *both* titles are informative
                // and the candidate actually has a stored title vector; otherwise
                // weight the title at 0 and score on the full text alone. This
                // stops a vague/empty title (e.g. just "[Bug]:") from burying a
                // genuine duplicate below the threshold.
                let use_title = query_title_informative
                    && !c.title_vec.is_empty()
                    && embed::is_informative_title(&c.title);
                let w = if use_title { self.cfg.title_weight } else { 0.0 };
                DupMatch {
                    number: c.number,
                    score: blend_score(
                        &q_full,
                        &q_title,
                        &c.vec,
                        &c.title_vec,
                        &full_mean,
                        &title_mean,
                        w,
                    ),
                    title: c.title,
                    is_open: c.is_open,
                }
            })
            .collect();

        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        Ok(scored)
    }

    /// Find likely duplicates among the source corpus (open + closed), given the
    /// query's full-text and title-only embeddings. `query_title_informative`
    /// (see `embed::is_informative_title`) gates whether the title is weighted.
    /// Applies threshold and top-K, and reports corpus-level stats.
    pub fn find_by_vec(
        &self,
        db: &Db,
        corpus_key: &str,
        query: &[f32],
        query_title: &[f32],
        query_title_informative: bool,
        exclude: Option<u64>,
    ) -> Result<DupOutcome> {
        let scored =
            self.score_all(db, corpus_key, query, query_title, query_title_informative, exclude)?;
        let corpus_size = scored.len();
        let total_above_threshold = scored.iter().filter(|m| m.score >= self.cfg.threshold).count();
        let matches: Vec<DupMatch> = scored
            .into_iter()
            .filter(|m| m.score >= self.cfg.threshold)
            .take(self.cfg.top_k)
            .collect();
        Ok(DupOutcome {
            matches,
            corpus_size,
            total_above_threshold,
        })
    }

    /// Render the comment body for a duplicate search `outcome` in `owner/name`
    /// (the repo the issue was filed in). Returns `None` when nothing to post.
    pub fn comment_body(&self, outcome: &DupOutcome, owner: &str, name: &str) -> Option<String> {
        if outcome.matches.is_empty() {
            return None;
        }
        let mut s = String::from(
            "This issue might be a duplicate of existing issues. Please check:\n\n",
        );
        for m in &outcome.matches {
            // Emit a GitHub cross-repo reference (`owner/repo#number`); GitHub
            // auto-renders it with the issue title, an open/closed icon, and a
            // hovercard — cleaner than a raw markdown title hyperlink. We show a
            // qualitative confidence tier rather than the raw cosine: the score
            // is a centered/blended ranking value, not a literal "% of matching
            // words", so a bare percentage reads as misleadingly precise/low.
            // Closed matches get a hint since they may already be fixed.
            let closed_hint = if m.is_open { "" } else { " · already closed (may be fixed)" };
            s.push_str(&format!(
                "- {}/{}#{} — {}{}\n",
                owner,
                name,
                m.number,
                match_label(m.score, self.cfg.threshold),
                closed_hint,
            ));
        }

        // Stats line: what we compared against and how many candidates qualified.
        let n = outcome.total_above_threshold;
        let plural = if n == 1 { "" } else { "s" };
        let mut stats = format!(
            "\n_Compared against {} open & closed issues in this repository — found {} likely duplicate{}",
            outcome.corpus_size, n, plural
        );
        if n > outcome.matches.len() {
            stats.push_str(&format!(", showing the top {}", outcome.matches.len()));
        }
        stats.push_str("._\n");
        s.push_str(&stats);

        s.push_str(
            "\n_Ranked by **semantic similarity**, so a match may describe the same problem in \
             different words. This is an automated suggestion, not a confirmed duplicate — \
             please verify before closing._",
        );
        Some(s)
    }
}

/// Turn a raw match score into a human confidence tier, scaled to how far the
/// score sits above the listing threshold (the floor below which nothing is
/// shown). This avoids presenting the centered cosine as a literal percentage,
/// which reads as misleadingly low for a genuine same-meaning/different-words
/// match. `threshold ≤ score ≤ 1.0` in practice.
fn match_label(score: f32, threshold: f32) -> &'static str {
    let headroom = (1.0 - threshold).max(f32::EPSILON);
    let rel = ((score - threshold) / headroom).clamp(0.0, 1.0);
    if rel >= 0.5 {
        "strong match"
    } else if rel >= 0.25 {
        "likely match"
    } else {
        "possible match"
    }
}

/// Blend a candidate's title-only and full-text similarity into one score.
/// Both vectors are decentered against their corpus mean before cosine (see
/// `embed::center`). A candidate with no stored title vector (pre-migration)
/// reuses its full-text score so the blend stays well-defined.
fn blend_score(
    q_full: &[f32],
    q_title: &[f32],
    c_full: &[f32],
    c_title: &[f32],
    full_mean: &[f32],
    title_mean: &[f32],
    title_weight: f32,
) -> f32 {
    let s_full = embed::cosine(q_full, &embed::center(c_full, full_mean));
    let s_title = if c_title.is_empty() {
        s_full
    } else {
        embed::cosine(q_title, &embed::center(c_title, title_mean))
    };
    title_weight * s_title + (1.0 - title_weight) * s_full
}

#[cfg(test)]
mod tests {
    use super::*;

    // No corpus mean (single-item corpora in these tests) → center() is a
    // no-op, so cosine sees the raw normalized vectors.
    const NONE: &[f32] = &[];

    #[test]
    fn title_weight_one_uses_only_title() {
        // Full-text vectors identical, title vectors orthogonal: with weight 1.0
        // the score must reflect the (orthogonal) titles, not the full text.
        let same = [1.0, 0.0, 0.0];
        let s = blend_score(&same, &[1.0, 0.0, 0.0], &same, &[0.0, 1.0, 0.0], NONE, NONE, 1.0);
        assert!(s.abs() < 1e-6, "weight 1.0 should ignore the matching full text: {s}");
    }

    #[test]
    fn title_weight_zero_ignores_title() {
        let qf = [1.0, 0.0, 0.0];
        let s = blend_score(&qf, &[0.0, 1.0, 0.0], &qf, &[1.0, 0.0, 0.0], NONE, NONE, 0.0);
        assert!((s - 1.0).abs() < 1e-6, "weight 0.0 should track full text only: {s}");
    }

    #[test]
    fn missing_title_vec_falls_back_to_full() {
        // Empty candidate title vector → full-text score regardless of weight.
        let qf = [1.0, 0.0, 0.0];
        let s = blend_score(&qf, &[0.5, 0.5, 0.0], &qf, NONE, NONE, NONE, 0.9);
        assert!((s - 1.0).abs() < 1e-6, "missing title vec should reuse full score: {s}");
    }

    #[test]
    fn match_label_tiers_scale_with_threshold() {
        let t = 0.45;
        // Just above the floor → lowest tier (the user's 0.49 case).
        assert_eq!(match_label(0.49, t), "possible match");
        // Roughly halfway between threshold and 1.0 → middle tier.
        assert_eq!(match_label(0.70, t), "likely match");
        // Near-identical → top tier.
        assert_eq!(match_label(0.95, t), "strong match");
        // A different threshold rescales the tiers.
        assert_eq!(match_label(0.55, 0.5), "possible match");
        assert_eq!(match_label(0.95, 0.5), "strong match");
    }

    #[test]
    fn blend_is_a_weighted_average() {
        // full sim = 1.0, title sim = 0.0, weight 0.25 → 0.75.
        let qf = [1.0, 0.0, 0.0];
        let s = blend_score(&qf, &[1.0, 0.0, 0.0], &qf, &[0.0, 1.0, 0.0], NONE, NONE, 0.25);
        assert!((s - 0.75).abs() < 1e-6, "expected 0.75, got {s}");
    }
}
