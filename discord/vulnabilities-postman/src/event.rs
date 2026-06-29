use serde::{Deserialize, Serialize};
use url::Url;

use crate::advisory::{Advisory, SourceKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventLane {
    CriticalVulnerability,
    SupplyChainIncident,
}

impl EventLane {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CriticalVulnerability => "critical_vulnerability",
            Self::SupplyChainIncident => "supply_chain_incident",
        }
    }
}

impl std::fmt::Display for EventLane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for EventLane {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "critical_vulnerability" => Ok(Self::CriticalVulnerability),
            "supply_chain_incident" => Ok(Self::SupplyChainIncident),
            other => Err(format!("unknown event lane {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventImpact {
    RemoteCodeExecution,
    AuthBypass,
    PrivilegeEscalation,
    InfoStealer,
    MaliciousPackage,
    CiCdCompromise,
    DataExposure,
    DenialOfService,
    Unknown,
}

impl EventImpact {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemoteCodeExecution => "remote_code_execution",
            Self::AuthBypass => "auth_bypass",
            Self::PrivilegeEscalation => "privilege_escalation",
            Self::InfoStealer => "info_stealer",
            Self::MaliciousPackage => "malicious_package",
            Self::CiCdCompromise => "ci_cd_compromise",
            Self::DataExposure => "data_exposure",
            Self::DenialOfService => "denial_of_service",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for EventImpact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for EventImpact {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "remote_code_execution" => Ok(Self::RemoteCodeExecution),
            "auth_bypass" => Ok(Self::AuthBypass),
            "privilege_escalation" => Ok(Self::PrivilegeEscalation),
            "info_stealer" => Ok(Self::InfoStealer),
            "malicious_package" => Ok(Self::MaliciousPackage),
            "ci_cd_compromise" => Ok(Self::CiCdCompromise),
            "data_exposure" => Ok(Self::DataExposure),
            "denial_of_service" => Ok(Self::DenialOfService),
            "unknown" => Ok(Self::Unknown),
            other => Err(format!("unknown event impact {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceTrust {
    Enrichment,
    ResearchBlog,
    TrustedIncidentReport,
    Vendor,
    KnownExploited,
}

impl SourceTrust {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enrichment => "enrichment",
            Self::ResearchBlog => "research_blog",
            Self::TrustedIncidentReport => "trusted_incident_report",
            Self::Vendor => "vendor",
            Self::KnownExploited => "known_exploited",
        }
    }
}

impl std::fmt::Display for SourceTrust {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for SourceTrust {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "enrichment" => Ok(Self::Enrichment),
            "research_blog" => Ok(Self::ResearchBlog),
            "trusted_incident_report" => Ok(Self::TrustedIncidentReport),
            "vendor" => Ok(Self::Vendor),
            "known_exploited" => Ok(Self::KnownExploited),
            other => Err(format!("unknown source trust {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEvidence {
    pub evidence_id: String,
    pub source: SourceKind,
    pub source_trust: SourceTrust,
    pub source_url: Option<String>,
    pub external_id: Option<String>,
    pub title: String,
    pub summary: Option<String>,
    pub cve_id: Option<String>,
    pub ghsa_id: Option<String>,
    pub osv_id: Option<String>,
    pub packages: Vec<String>,
    pub products: Vec<String>,
    pub ecosystems: Vec<String>,
    pub affected_versions: Vec<String>,
    pub patched_versions: Vec<String>,
    pub published_at: Option<i64>,
    pub raw_json: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityEvent {
    pub event_id: String,
    pub lane: EventLane,
    pub canonical_key: String,
    pub title: String,
    pub summary: Option<String>,
    pub impact: EventImpact,
    pub confidence: f32,
    pub community_relevance: f32,
    pub review_reason: String,
    pub exploration: bool,
    pub source_url: Option<String>,
    pub cve_id: Option<String>,
    pub ghsa_id: Option<String>,
    pub osv_id: Option<String>,
    pub packages: Vec<String>,
    pub products: Vec<String>,
    pub ecosystems: Vec<String>,
    pub affected_versions: Vec<String>,
    pub patched_versions: Vec<String>,
    pub evidence: Vec<EventEvidence>,
    pub first_seen_at: Option<i64>,
    pub last_seen_at: Option<i64>,
    pub raw_json: serde_json::Value,
}

pub fn advisory_to_evidence(advisory: &Advisory) -> EventEvidence {
    let affected_versions = version_lines(&advisory.normalized_json, "affected");
    let patched_versions = version_lines(&advisory.normalized_json, "patched");
    EventEvidence {
        evidence_id: format!("evidence:{}:{}", advisory.source, advisory.advisory_id),
        source: advisory.source,
        source_trust: source_trust(advisory),
        source_url: advisory.source_url.clone(),
        external_id: advisory
            .cve_id
            .clone()
            .or(advisory.ghsa_id.clone())
            .or(advisory.osv_id.clone())
            .or_else(|| Some(advisory.advisory_id.clone())),
        title: advisory.title.clone(),
        summary: advisory.summary.clone().or(advisory.description.clone()),
        cve_id: advisory.cve_id.clone(),
        ghsa_id: advisory.ghsa_id.clone(),
        osv_id: advisory.osv_id.clone(),
        packages: advisory.package_name.clone().into_iter().collect(),
        products: advisory
            .product
            .clone()
            .or(advisory.vendor.clone())
            .into_iter()
            .collect(),
        ecosystems: advisory.ecosystem.clone().into_iter().collect(),
        affected_versions,
        patched_versions,
        published_at: advisory.published_at,
        raw_json: advisory.normalized_json.clone(),
    }
}

pub fn evidence_to_event(evidence: &EventEvidence) -> SecurityEvent {
    let text = searchable_evidence_text(evidence);
    let lane = classify_lane(&text, evidence);
    let impact = classify_impact(&text);
    let canonical_key = canonical_key(evidence);
    let event_id = format!("event:{}", crate::util::stable_token(&canonical_key));
    let confidence = match evidence.source_trust {
        SourceTrust::KnownExploited => 0.95,
        SourceTrust::Vendor | SourceTrust::TrustedIncidentReport => 0.90,
        SourceTrust::ResearchBlog => 0.65,
        SourceTrust::Enrichment => 0.45,
    };
    SecurityEvent {
        event_id,
        lane,
        canonical_key,
        title: evidence.title.clone(),
        summary: evidence.summary.clone(),
        impact,
        confidence,
        community_relevance: default_community_relevance(evidence),
        review_reason: default_review_reason(evidence, impact),
        exploration: false,
        source_url: evidence.source_url.clone(),
        cve_id: evidence.cve_id.clone(),
        ghsa_id: evidence.ghsa_id.clone(),
        osv_id: evidence.osv_id.clone(),
        packages: evidence.packages.clone(),
        products: evidence.products.clone(),
        ecosystems: evidence.ecosystems.clone(),
        affected_versions: evidence.affected_versions.clone(),
        patched_versions: evidence.patched_versions.clone(),
        evidence: vec![evidence.clone()],
        first_seen_at: evidence.published_at,
        last_seen_at: evidence.published_at,
        raw_json: evidence.raw_json.clone(),
    }
}

pub fn event_source_links(event: &SecurityEvent) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(url) = event.source_url.as_deref().and_then(valid_http_url) {
        urls.push(url);
    }
    for evidence in &event.evidence {
        if let Some(url) = evidence.source_url.as_deref().and_then(valid_http_url)
            && !urls.contains(&url)
        {
            urls.push(url);
        }
    }
    if urls.is_empty()
        && let Some(cve) = event.cve_id.as_deref()
    {
        urls.push(format!("https://nvd.nist.gov/vuln/detail/{cve}"));
    }
    urls
}

fn valid_http_url(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Some(url.to_string())
}

fn source_trust(advisory: &Advisory) -> SourceTrust {
    if advisory.known_exploited || advisory.source == SourceKind::CisaKev {
        SourceTrust::KnownExploited
    } else if advisory.source == SourceKind::Nvd {
        SourceTrust::Enrichment
    } else {
        SourceTrust::Vendor
    }
}

fn classify_lane(text: &str, evidence: &EventEvidence) -> EventLane {
    let supply_chain_terms = [
        "supply chain",
        "malicious package",
        "compromised",
        "credential theft",
        "credentials",
        "postinstall",
        "autoload",
        "token theft",
        "github token",
        "ci/cd",
        "ci cd",
    ];
    if evidence.cve_id.is_none() && supply_chain_terms.iter().any(|term| text.contains(term)) {
        EventLane::SupplyChainIncident
    } else {
        EventLane::CriticalVulnerability
    }
}

fn classify_impact(text: &str) -> EventImpact {
    if text.contains("remote code execution") || text.contains(" rce") || text.contains("rce ") {
        EventImpact::RemoteCodeExecution
    } else if text.contains("authentication bypass") || text.contains("auth bypass") {
        EventImpact::AuthBypass
    } else if text.contains("privilege escalation") {
        EventImpact::PrivilegeEscalation
    } else if text.contains("malicious package")
        || text.contains("compromised npm package")
        || text.contains("package compromise")
        || text.contains("postinstall")
        || text.contains("autoload")
    {
        EventImpact::MaliciousPackage
    } else if text.contains("infostealer")
        || text.contains("info stealer")
        || text.contains("credential theft")
        || text.contains("steal developer credentials")
        || text.contains("steal github tokens")
    {
        EventImpact::InfoStealer
    } else if text.contains("ci/cd") || text.contains("ci cd") || text.contains("workflow") {
        EventImpact::CiCdCompromise
    } else if text.contains("data exposure") || text.contains("memory disclosure") {
        EventImpact::DataExposure
    } else if text.contains("denial of service") || text.contains(" dos ") {
        EventImpact::DenialOfService
    } else {
        EventImpact::Unknown
    }
}

fn canonical_key(evidence: &EventEvidence) -> String {
    evidence
        .cve_id
        .clone()
        .or(evidence.ghsa_id.clone())
        .or(evidence.osv_id.clone())
        .or(evidence.external_id.clone())
        .unwrap_or_else(|| evidence.title.to_lowercase())
}

fn searchable_evidence_text(evidence: &EventEvidence) -> String {
    [
        evidence.title.as_str(),
        evidence.summary.as_deref().unwrap_or(""),
        &evidence.packages.join(" "),
        &evidence.products.join(" "),
        &evidence.ecosystems.join(" "),
    ]
    .join(" ")
    .to_lowercase()
}

fn default_review_reason(evidence: &EventEvidence, impact: EventImpact) -> String {
    match evidence.source_trust {
        SourceTrust::TrustedIncidentReport => {
            format!("trusted incident report with {impact} signal")
        }
        SourceTrust::KnownExploited => "known exploited vulnerability signal".to_string(),
        SourceTrust::Vendor => format!("trusted vendor source with {impact} signal"),
        SourceTrust::ResearchBlog => format!("research source with {impact} signal"),
        SourceTrust::Enrichment => format!("enrichment source with {impact} signal"),
    }
}

fn default_community_relevance(evidence: &EventEvidence) -> f32 {
    match evidence.source_trust {
        SourceTrust::KnownExploited => 0.95,
        SourceTrust::Vendor | SourceTrust::TrustedIncidentReport => 0.85,
        SourceTrust::ResearchBlog => 0.45,
        SourceTrust::Enrichment => 0.20,
    }
}

fn version_lines(value: &serde_json::Value, kind: &str) -> Vec<String> {
    let keys: &[&str] = match kind {
        "affected" => &[
            "affected_versions",
            "affectedVersions",
            "vulnerable_versions",
            "vulnerableVersions",
        ],
        _ => &[
            "patched_versions",
            "patchedVersions",
            "fixed_versions",
            "fixedVersions",
        ],
    };
    keys.iter()
        .flat_map(|key| json_lines(&value[key]))
        .collect::<Vec<_>>()
}

fn json_lines(value: &serde_json::Value) -> Vec<String> {
    if let Some(items) = value.as_array() {
        items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect()
    } else if let Some(line) = value.as_str() {
        vec![line.to_string()]
    } else {
        Vec::new()
    }
}
