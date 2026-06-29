use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    CisaKev,
    Nvd,
    Github,
    Osv,
    VendorRss,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CisaKev => "cisa_kev",
            Self::Nvd => "nvd",
            Self::Github => "github",
            Self::Osv => "osv",
            Self::VendorRss => "vendor_rss",
        }
    }
}

impl std::fmt::Display for SourceKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for SourceKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "cisa_kev" => Ok(Self::CisaKev),
            "nvd" => Ok(Self::Nvd),
            "github" => Ok(Self::Github),
            "osv" => Ok(Self::Osv),
            "vendor_rss" => Ok(Self::VendorRss),
            other => Err(format!("unknown source kind {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Advisory {
    pub advisory_id: String,
    pub canonical_id: Option<String>,
    pub source: SourceKind,
    pub title: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub cve_id: Option<String>,
    pub ghsa_id: Option<String>,
    pub osv_id: Option<String>,
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub ecosystem: Option<String>,
    pub package_name: Option<String>,
    pub severity: Option<String>,
    pub cvss_score: Option<f32>,
    pub cwe: Option<String>,
    pub known_exploited: bool,
    pub source_url: Option<String>,
    pub published_at: Option<i64>,
    pub modified_at: Option<i64>,
    pub normalized_json: serde_json::Value,
}

pub fn canonical_id(
    cve_id: Option<&str>,
    ghsa_id: Option<&str>,
    osv_id: Option<&str>,
    fallback: &str,
) -> String {
    cve_id
        .or(ghsa_id)
        .or(osv_id)
        .unwrap_or(fallback)
        .to_string()
}
