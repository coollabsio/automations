use crate::{
    advisory::{Advisory, SourceKind, canonical_id},
    util::parse_time,
};

pub const CISA_KEV_JSON: &str =
    "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";

pub fn parse(value: &serde_json::Value) -> anyhow::Result<Vec<Advisory>> {
    let mut advisories = Vec::new();
    for item in value["vulnerabilities"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        let cve = item["cveID"].as_str().map(str::to_string);
        let vendor = item["vendorProject"].as_str().map(str::to_string);
        let product = item["product"].as_str().map(str::to_string);
        let title = item["vulnerabilityName"]
            .as_str()
            .or(cve.as_deref())
            .unwrap_or("CISA KEV advisory")
            .to_string();
        let advisory_id = canonical_id(
            cve.as_deref(),
            None,
            None,
            &format!("VENDOR:cisa_kev:{title}"),
        );
        advisories.push(Advisory {
            canonical_id: Some(advisory_id.clone()),
            advisory_id,
            source: SourceKind::CisaKev,
            title,
            summary: item["shortDescription"].as_str().map(str::to_string),
            description: item["requiredAction"].as_str().map(str::to_string),
            cve_id: cve,
            ghsa_id: None,
            osv_id: None,
            vendor,
            product,
            ecosystem: None,
            package_name: None,
            severity: None,
            cvss_score: None,
            cwe: None,
            known_exploited: true,
            source_url: item["notes"].as_str().map(str::to_string),
            published_at: item["dateAdded"].as_str().and_then(parse_time),
            modified_at: None,
            normalized_json: item,
        });
    }
    Ok(advisories)
}
