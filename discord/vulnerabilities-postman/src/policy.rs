use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::Deserialize;

pub const RELEVANCE_POLICY_RELATIVE_PATH: &str = "config/relevance-policy.json";

const DEFAULT_RELEVANCE_POLICY_JSON: &str = include_str!("../config/relevance-policy.json");

#[derive(Debug, Clone, Deserialize)]
pub struct RelevancePolicyFile {
    pub interest_vendors: Vec<String>,
    pub coding_watchlist: Vec<String>,
    pub major_surface_categories: Vec<PolicyTermCategory>,
    pub keywords_positive: Vec<String>,
    pub keywords_negative: Vec<String>,
    pub incident_feeds: Vec<PolicyIncidentFeed>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyTermCategory {
    pub name: String,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyIncidentFeed {
    pub name: String,
    pub url: String,
}

impl RelevancePolicyFile {
    pub fn default_policy() -> Self {
        Self::from_json(DEFAULT_RELEVANCE_POLICY_JSON).expect("embedded relevance policy is valid")
    }

    pub fn from_default_path(base_dir: Option<&Path>) -> anyhow::Result<Self> {
        let path = relevance_policy_path(base_dir);
        if path.exists() {
            Self::from_path(&path)
        } else {
            Ok(Self::default_policy())
        }
    }

    pub fn from_path(path: &Path) -> anyhow::Result<Self> {
        let json = fs::read_to_string(path)
            .with_context(|| format!("failed to read relevance policy {}", path.display()))?;
        Self::from_json(&json)
            .with_context(|| format!("failed to parse relevance policy {}", path.display()))
    }

    pub fn from_json(json: &str) -> anyhow::Result<Self> {
        let mut policy: Self = serde_json::from_str(json)?;
        policy.normalize();
        policy.validate()?;
        Ok(policy)
    }

    pub fn major_surface_terms(&self) -> Vec<String> {
        let mut terms = self
            .major_surface_categories
            .iter()
            .flat_map(|category| category.terms.iter().cloned())
            .collect::<Vec<_>>();
        dedup_preserving_order(&mut terms);
        terms
    }

    fn normalize(&mut self) {
        normalize_terms(&mut self.interest_vendors);
        normalize_terms(&mut self.coding_watchlist);
        normalize_terms(&mut self.keywords_positive);
        normalize_terms(&mut self.keywords_negative);
        for category in &mut self.major_surface_categories {
            category.name = category.name.trim().to_string();
            normalize_terms(&mut category.terms);
        }
        self.major_surface_categories
            .retain(|category| !category.name.is_empty() && !category.terms.is_empty());
        for feed in &mut self.incident_feeds {
            feed.name = feed.name.trim().to_string();
            feed.url = feed.url.trim().to_string();
        }
        self.incident_feeds
            .retain(|feed| !feed.name.is_empty() && !feed.url.is_empty());
    }

    fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.major_surface_categories.is_empty(),
            "relevance policy must include at least one major surface category"
        );
        for feed in &self.incident_feeds {
            let url = url::Url::parse(&feed.url)
                .with_context(|| format!("incident feed URL is invalid: {}", feed.url))?;
            anyhow::ensure!(
                url.scheme() == "https",
                "incident feed URL must use HTTPS: {}",
                feed.url
            );
        }
        Ok(())
    }
}

fn relevance_policy_path(base_dir: Option<&Path>) -> PathBuf {
    base_dir
        .unwrap_or_else(|| Path::new("."))
        .join(RELEVANCE_POLICY_RELATIVE_PATH)
}

fn normalize_terms(terms: &mut Vec<String>) {
    for term in terms.iter_mut() {
        *term = term.trim().to_lowercase();
    }
    terms.retain(|term| !term.is_empty());
    dedup_preserving_order(terms);
}

fn dedup_preserving_order(terms: &mut Vec<String>) {
    let mut seen = HashSet::new();
    terms.retain(|term| seen.insert(term.clone()));
}
