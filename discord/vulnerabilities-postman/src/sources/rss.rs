use crate::{
    advisory::SourceKind,
    event::{EventEvidence, SourceTrust},
    util::{now_unix, parse_time},
};

const INCIDENT_FEED_LOOKBACK_SECONDS: i64 = 2 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct IncidentFeed {
    pub name: String,
    pub url: String,
    pub trust: SourceTrust,
}

pub fn parse_incident_feed(xml: &str, feed: &IncidentFeed) -> anyhow::Result<Vec<EventEvidence>> {
    let mut evidence = Vec::new();
    for item in feed_items(xml) {
        let title = first_tag(&item, "title").unwrap_or_else(|| feed.name.clone());
        let link = first_tag(&item, "link")
            .or_else(|| first_attr(&item, "link", "href"))
            .or_else(|| Some(feed.url.clone()));
        let summary = first_tag(&item, "description")
            .or_else(|| first_tag(&item, "summary"))
            .or_else(|| first_tag(&item, "content"));
        let published_at = first_tag(&item, "published")
            .or_else(|| first_tag(&item, "updated"))
            .or_else(|| first_tag(&item, "pubDate"))
            .and_then(|value| parse_time(&value));
        if !is_recent_feed_entry(published_at) {
            continue;
        }
        let text = format!("{} {}", title, summary.as_deref().unwrap_or("")).to_lowercase();
        if !looks_like_security_incident(&text) {
            continue;
        }
        let external_id = link
            .as_deref()
            .map(source_slug)
            .or_else(|| Some(title.to_lowercase().replace(' ', "-")));
        evidence.push(EventEvidence {
            evidence_id: format!(
                "evidence:{}:{}",
                feed.name.to_lowercase().replace(' ', "-"),
                external_id.clone().unwrap_or_else(|| "unknown".to_string())
            ),
            source: SourceKind::VendorRss,
            source_trust: feed.trust,
            source_url: link,
            external_id,
            title,
            summary,
            cve_id: None,
            ghsa_id: None,
            osv_id: None,
            packages: package_hints(&text),
            products: product_hints(&text),
            ecosystems: ecosystem_hints(&text),
            affected_versions: Vec::new(),
            patched_versions: Vec::new(),
            published_at,
            raw_json: serde_json::json!({
                "feed_name": feed.name,
                "feed_url": feed.url,
            }),
        });
    }
    Ok(evidence)
}

fn is_recent_feed_entry(published_at: Option<i64>) -> bool {
    let Some(published_at) = published_at else {
        return false;
    };
    now_unix().saturating_sub(published_at) <= INCIDENT_FEED_LOOKBACK_SECONDS
}

fn feed_items(xml: &str) -> Vec<String> {
    let item_tag = sections(xml, "item");
    if !item_tag.is_empty() {
        return item_tag;
    }
    sections(xml, "entry")
}

fn sections(xml: &str, tag: &str) -> Vec<String> {
    let mut items = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_start = &rest[start..];
        let Some(open_end) = after_start.find('>') else {
            break;
        };
        let content_start = start + open_end + 1;
        let Some(close_start) = rest[content_start..].find(&close) else {
            break;
        };
        let content_end = content_start + close_start;
        items.push(rest[content_start..content_end].to_string());
        rest = &rest[content_end + close.len()..];
    }
    items
}

fn first_tag(value: &str, tag: &str) -> Option<String> {
    sections(value, tag).into_iter().next().map(|value| {
        decode_entities(value.trim())
            .trim()
            .trim_start_matches("<![CDATA[")
            .trim_end_matches("]]>")
            .trim()
            .to_string()
    })
}

fn first_attr(value: &str, tag: &str, attr: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = value.find(&open)?;
    let end = value[start..].find('>')? + start;
    let tag_text = &value[start..end];
    let needle = format!("{attr}=\"");
    let attr_start = tag_text.find(&needle)? + needle.len();
    let attr_end = tag_text[attr_start..].find('"')? + attr_start;
    Some(decode_entities(&tag_text[attr_start..attr_end]))
}

fn looks_like_security_incident(text: &str) -> bool {
    let incident_terms = [
        "supply chain attack",
        "malicious package",
        "package compromised",
        "packages compromised",
        "compromised package",
        "compromised packages",
        "compromised maintainer",
        "compromised npm",
        "credential theft",
        "secrets stolen",
        "stolen secrets",
        "exfiltrat",
        "postinstall",
        "autoload",
        "backdoor",
        "infostealer",
        "info stealer",
        "malware",
        "campaign",
        "hijack",
        "poison",
    ];
    let educational_or_product_post = [
        "introducing ",
        "we're excited",
        "we’re excited",
        "announce",
        "release of our",
        "learn how",
        "how to secure",
        "securing ",
    ]
    .iter()
    .any(|term| text.contains(term));
    let strong_incident = incident_terms.iter().any(|term| text.contains(term));
    strong_incident && !educational_or_product_post
}

fn ecosystem_hints(text: &str) -> Vec<String> {
    let mut ecosystems = Vec::new();
    for (term, ecosystem) in [
        ("npm", "npm"),
        ("pypi", "PyPI"),
        ("packagist", "Packagist"),
        ("composer", "Packagist"),
        ("crates.io", "crates.io"),
        ("vscode", "VS Code Marketplace"),
        ("vs code", "VS Code Marketplace"),
    ] {
        if text.contains(term) && !ecosystems.iter().any(|item| item == ecosystem) {
            ecosystems.push(ecosystem.to_string());
        }
    }
    ecosystems
}

fn product_hints(text: &str) -> Vec<String> {
    let mut products = Vec::new();
    for product in ["tanstack", "nx console", "github actions", "composer"] {
        if text.contains(product) {
            products.push(product.to_string());
        }
    }
    products
}

fn package_hints(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|token| token.trim_matches(|ch: char| matches!(ch, ',' | '.' | ':' | ';' | ')' | '(')))
        .filter(|token| token.starts_with('@') || token.contains('/'))
        .map(str::to_string)
        .take(12)
        .collect()
}

fn source_slug(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(url)
        .to_string()
}

fn decode_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}
