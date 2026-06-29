use crate::{
    advisory::{Advisory, SourceKind, canonical_id},
    sources::versions,
};

pub fn parse_vulnerability(item: &serde_json::Value) -> anyhow::Result<Advisory> {
    let osv_id = item["id"].as_str().map(str::to_string);
    let aliases = item["aliases"].as_array().cloned().unwrap_or_default();
    let cve = aliases
        .iter()
        .filter_map(|v| v.as_str())
        .find(|alias| alias.starts_with("CVE-"))
        .map(str::to_string);
    let ghsa = aliases
        .iter()
        .filter_map(|v| v.as_str())
        .find(|alias| alias.starts_with("GHSA-"))
        .map(str::to_string);
    let package = item["affected"]
        .as_array()
        .and_then(|items| items.first())
        .map(|v| &v["package"]);
    let ecosystem = package
        .and_then(|v| v["ecosystem"].as_str())
        .map(str::to_string);
    let package_name = package.and_then(|v| v["name"].as_str()).map(str::to_string);
    let fallback = osv_id
        .clone()
        .map(|id| format!("OSV:{id}"))
        .unwrap_or_else(|| "VENDOR:osv:unknown".to_string());
    let advisory_id = canonical_id(
        cve.as_deref(),
        ghsa.as_deref(),
        osv_id.as_deref(),
        &fallback,
    );
    let (affected_versions, patched_versions) = versions::osv_versions(item);
    Ok(Advisory {
        canonical_id: Some(advisory_id.clone()),
        advisory_id,
        source: SourceKind::Osv,
        title: item["summary"]
            .as_str()
            .unwrap_or("OSV vulnerability")
            .to_string(),
        summary: item["summary"].as_str().map(str::to_string),
        description: item["details"].as_str().map(str::to_string),
        cve_id: cve,
        ghsa_id: ghsa,
        osv_id,
        vendor: None,
        product: package_name.clone(),
        ecosystem,
        package_name,
        severity: item["database_specific"]["severity"]
            .as_str()
            .map(str::to_string),
        cvss_score: None,
        cwe: None,
        known_exploited: false,
        source_url: item["references"]
            .as_array()
            .and_then(|items| items.first())
            .and_then(|v| v["url"].as_str())
            .map(str::to_string),
        published_at: None,
        modified_at: None,
        normalized_json: versions::with_version_lines(
            item.clone(),
            affected_versions,
            patched_versions,
        ),
    })
}
