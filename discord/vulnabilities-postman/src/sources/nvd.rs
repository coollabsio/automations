use crate::{
    advisory::{Advisory, SourceKind, canonical_id},
    sources::versions,
    util::parse_time,
};
use time::{Duration, OffsetDateTime, macros::format_description};
use url::Url;

pub const NVD_CVE_API: &str = "https://services.nvd.nist.gov/rest/json/cves/2.0?resultsPerPage=50";

pub fn cve_api_url_for_window(end_unix: i64, lookback_hours: u64) -> anyhow::Result<String> {
    let end = OffsetDateTime::from_unix_timestamp(end_unix)?;
    let start = end - Duration::hours(lookback_hours as i64);
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].000");
    let url = Url::parse_with_params(
        "https://services.nvd.nist.gov/rest/json/cves/2.0",
        [
            ("resultsPerPage", "50".to_string()),
            ("lastModStartDate", start.format(format)?),
            ("lastModEndDate", end.format(format)?),
        ],
    )?;
    Ok(url.to_string())
}

pub fn parse_response(value: &serde_json::Value) -> anyhow::Result<Vec<Advisory>> {
    let mut advisories = Vec::new();
    for item in value["vulnerabilities"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        advisories.push(parse_vulnerability(&item)?);
    }
    Ok(advisories)
}

pub fn parse_vulnerability(item: &serde_json::Value) -> anyhow::Result<Advisory> {
    let cve = &item["cve"];
    let cve_id = cve["id"].as_str().map(str::to_string);
    let description = cve["descriptions"]
        .as_array()
        .and_then(|items| items.iter().find(|desc| desc["lang"] == "en"))
        .and_then(|desc| desc["value"].as_str())
        .map(str::to_string);
    let (severity, cvss_score) = cvss(cve);
    let cwe = cve["weaknesses"]
        .as_array()
        .and_then(|items| items.first())
        .and_then(|weakness| weakness["description"].as_array())
        .and_then(|items| items.iter().find(|desc| desc["lang"] == "en"))
        .and_then(|desc| desc["value"].as_str())
        .map(str::to_string);
    let source_url = cve["references"]["referenceData"]
        .as_array()
        .and_then(|items| items.first())
        .and_then(|reference| reference["url"].as_str())
        .map(str::to_string)
        .or_else(|| {
            cve_id
                .as_ref()
                .map(|id| format!("https://nvd.nist.gov/vuln/detail/{id}"))
        });
    let advisory_id = canonical_id(cve_id.as_deref(), None, None, "VENDOR:nvd:unknown");
    let normalized_json =
        versions::with_version_lines(item.clone(), versions::nvd_versions(cve), Vec::new());
    Ok(Advisory {
        canonical_id: Some(advisory_id.clone()),
        advisory_id: advisory_id.clone(),
        source: SourceKind::Nvd,
        title: advisory_id,
        summary: description.clone(),
        description,
        cve_id,
        ghsa_id: None,
        osv_id: None,
        vendor: None,
        product: None,
        ecosystem: None,
        package_name: None,
        severity,
        cvss_score,
        cwe,
        known_exploited: false,
        source_url,
        published_at: cve["published"].as_str().and_then(parse_time),
        modified_at: cve["lastModified"].as_str().and_then(parse_time),
        normalized_json,
    })
}

fn cvss(cve: &serde_json::Value) -> (Option<String>, Option<f32>) {
    for key in [
        "cvssMetricV40",
        "cvssMetricV31",
        "cvssMetricV30",
        "cvssMetricV2",
    ] {
        if let Some(metric) = cve["metrics"][key]
            .as_array()
            .and_then(|items| items.first())
        {
            let data = &metric["cvssData"];
            let score = data["baseScore"].as_f64().map(|v| v as f32);
            let severity = data["baseSeverity"]
                .as_str()
                .or_else(|| metric["baseSeverity"].as_str())
                .map(str::to_string);
            return (severity, score);
        }
    }
    (None, None)
}
