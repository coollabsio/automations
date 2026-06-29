use crate::{
    advisory::{Advisory, SourceKind, canonical_id},
    sources::versions,
    util::parse_time,
};

pub const GITHUB_ADVISORIES_URL: &str =
    "https://api.github.com/advisories?per_page=50&sort=updated&direction=desc";

pub fn parse_response(value: &serde_json::Value) -> anyhow::Result<Vec<Advisory>> {
    value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GitHub advisories response was not an array"))?
        .iter()
        .map(parse_advisory)
        .collect()
}

pub fn parse_advisory(item: &serde_json::Value) -> anyhow::Result<Advisory> {
    let ghsa = item["ghsa_id"].as_str().map(str::to_string);
    let cve = item["cve_id"]
        .as_str()
        .filter(|v| !v.is_empty())
        .map(str::to_string);
    let first_package = item["vulnerabilities"]
        .as_array()
        .and_then(|items| items.first());
    let ecosystem = first_package
        .and_then(|v| v["package"]["ecosystem"].as_str())
        .map(str::to_string);
    let package_name = first_package
        .and_then(|v| v["package"]["name"].as_str())
        .map(str::to_string);
    let fallback = ghsa
        .clone()
        .unwrap_or_else(|| "VENDOR:github:unknown".to_string());
    let advisory_id = canonical_id(cve.as_deref(), ghsa.as_deref(), None, &fallback);
    let (affected_versions, patched_versions) = versions::github_versions(item);
    let title = item["summary"]
        .as_str()
        .unwrap_or("GitHub security advisory")
        .to_string();
    Ok(Advisory {
        canonical_id: Some(advisory_id.clone()),
        advisory_id,
        source: SourceKind::Github,
        title: title.clone(),
        summary: github_summary(
            &title,
            item["description"].as_str(),
            item["summary"].as_str(),
        ),
        description: item["description"].as_str().map(str::to_string),
        cve_id: cve,
        ghsa_id: ghsa,
        osv_id: None,
        vendor: None,
        product: package_name.clone(),
        ecosystem,
        package_name,
        severity: item["severity"].as_str().map(str::to_string),
        cvss_score: item["cvss"]["score"].as_f64().map(|v| v as f32),
        cwe: item["cwes"]
            .as_array()
            .and_then(|items| items.first())
            .and_then(|cwe| cwe["cwe_id"].as_str())
            .map(str::to_string),
        known_exploited: false,
        source_url: item["html_url"].as_str().map(str::to_string),
        published_at: item["published_at"].as_str().and_then(parse_time),
        modified_at: item["updated_at"].as_str().and_then(parse_time),
        normalized_json: versions::with_version_lines(
            item.clone(),
            affected_versions,
            patched_versions,
        ),
    })
}

fn github_summary(
    title: &str,
    description: Option<&str>,
    fallback_summary: Option<&str>,
) -> Option<String> {
    description
        .and_then(first_useful_description_paragraph)
        .or_else(|| fallback_summary.filter(|summary| !same_text(summary, title)))
        .map(str::to_string)
}

fn first_useful_description_paragraph(description: &str) -> Option<&str> {
    description.split("\n\n").map(str::trim).find(|paragraph| {
        !paragraph.is_empty()
            && !paragraph.starts_with('#')
            && !paragraph.starts_with("```")
            && !paragraph.starts_with('-')
    })
}

fn same_text(left: &str, right: &str) -> bool {
    normalize_text(left) == normalize_text(right)
}

fn normalize_text(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
