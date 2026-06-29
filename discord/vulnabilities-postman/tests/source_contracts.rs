mod common;
use common::*;

#[test]
fn source_normalizers_map_public_advisories() {
    let kev = json!({
        "vulnerabilities": [{
            "cveID": "CVE-2026-0001",
            "vendorProject": "Fortinet",
            "product": "FortiOS",
            "vulnerabilityName": "FortiOS auth bypass",
            "shortDescription": "Authentication bypass vulnerability.",
            "dateAdded": "2026-06-01",
            "requiredAction": "Apply updates",
            "notes": "https://vendor.example/advisory"
        }]
    });
    let kev_items = cisa_kev::parse(&kev).unwrap();
    assert_eq!(kev_items[0].advisory_id, "CVE-2026-0001");
    assert!(kev_items[0].known_exploited);

    let nvd_item = nvd::parse_vulnerability(&json!({
        "cve": {
            "id": "CVE-2026-0002",
            "published": "2026-06-01T00:00:00.000",
            "lastModified": "2026-06-02T00:00:00.000",
            "descriptions": [{"lang": "en", "value": "A critical RCE."}],
            "metrics": {"cvssMetricV31": [{"cvssData": {"baseScore": 9.8, "baseSeverity": "CRITICAL"}}]},
            "weaknesses": [{"description": [{"lang": "en", "value": "CWE-79"}]}],
            "references": {"referenceData": [{"url": "https://nvd.nist.gov/vuln/detail/CVE-2026-0002"}]},
            "configurations": [{
                "nodes": [{
                    "cpeMatch": [{
                        "vulnerable": true,
                        "criteria": "cpe:2.3:a:example:server:*:*:*:*:*:*:*:*",
                        "versionStartIncluding": "1.0.0",
                        "versionEndExcluding": "1.2.0"
                    }]
                }]
            }]
        }
    })).unwrap();
    assert_eq!(nvd_item.cvss_score, Some(9.8));
    assert_eq!(
        nvd_item.normalized_json["affected_versions"][0],
        "Affects Example Server from `1.0.0` before `1.2.0`"
    );

    let ghsa_item = github_advisories::parse_advisory(&json!({
        "ghsa_id": "GHSA-abcd-efgh-ijkl",
        "cve_id": "CVE-2026-0003",
        "summary": "Package vuln",
        "description": "Package vulnerability",
        "severity": "high",
        "html_url": "https://github.com/advisories/GHSA-abcd-efgh-ijkl",
        "published_at": "2026-06-01T00:00:00Z",
        "updated_at": "2026-06-02T00:00:00Z",
        "vulnerabilities": [{
            "package": {"ecosystem": "npm", "name": "left-pad"},
            "vulnerable_version_range": ">= 1.0.0, < 1.2.0",
            "first_patched_version": {"identifier": "1.2.0"}
        }]
    }))
    .unwrap();
    assert_eq!(ghsa_item.advisory_id, "CVE-2026-0003");
    assert_eq!(ghsa_item.ghsa_id.as_deref(), Some("GHSA-abcd-efgh-ijkl"));
    assert_eq!(
        ghsa_item.normalized_json["affected_versions"][0],
        "Affects left-pad `>= 1.0.0, < 1.2.0`"
    );
    assert_eq!(
        ghsa_item.normalized_json["patched_versions"][0],
        "Fixed in left-pad `1.2.0`"
    );
    assert_eq!(ghsa_item.published_at, Some(1_780_272_000));
    assert_eq!(ghsa_item.modified_at, Some(1_780_358_400));
    let ghsa_items = github_advisories::parse_response(&json!([{
        "ghsa_id": "GHSA-list-item-0001",
        "cve_id": "CVE-2026-0005",
        "summary": "Another package vuln",
        "description": "Another package vulnerability",
        "severity": "medium",
        "html_url": "https://github.com/advisories/GHSA-list-item-0001",
        "vulnerabilities": []
    }]))
    .unwrap();
    assert_eq!(ghsa_items[0].advisory_id, "CVE-2026-0005");
    assert!(github_advisories::GITHUB_ADVISORIES_URL.contains("api.github.com/advisories"));

    let osv_item = osv::parse_vulnerability(&json!({
        "id": "OSV-2026-1",
        "aliases": ["GHSA-1111-2222-3333", "CVE-2026-0004"],
        "summary": "OSV vuln",
        "details": "A vulnerability",
        "database_specific": {"severity": "HIGH"},
        "affected": [{
            "package": {"ecosystem": "crates.io", "name": "demo"},
            "ranges": [{"events": [{"introduced": "0.1.0"}, {"fixed": "0.2.0"}]}]
        }],
        "references": [{"url": "https://osv.dev/vulnerability/OSV-2026-1"}]
    }))
    .unwrap();
    assert_eq!(osv_item.advisory_id, "CVE-2026-0004");
    assert_eq!(osv_item.osv_id.as_deref(), Some("OSV-2026-1"));
    assert_eq!(
        osv_item.normalized_json["affected_versions"][0],
        "Affects demo from `0.1.0`"
    );
    assert_eq!(
        osv_item.normalized_json["patched_versions"][0],
        "Fixed in demo `0.2.0`"
    );
}

#[test]
fn trusted_incident_rss_feed_maps_supply_chain_reports_to_evidence() {
    let published_at = now_unix() - 60 * 60;
    let published = timestamp_rfc3339(published_at);
    let feed = r#"
        <rss><channel>
          <item>
            <title>Popular TanStack Start npm package compromised</title>
            <link>https://socket.dev/blog/tanstack-start-package-compromised</link>
            <description>Attackers published a malicious package release that steals GitHub tokens through postinstall execution.</description>
            <pubDate>PUBLISHED_AT</pubDate>
          </item>
          <item>
            <title>Weekly company update</title>
            <link>https://example.com/company</link>
            <description>Nothing about security.</description>
          </item>
        </channel></rss>
    "#
    .replace("PUBLISHED_AT", &published);

    let items = parse_incident_feed(
        &feed,
        &IncidentFeed {
            name: "Socket.dev".to_string(),
            url: "https://socket.dev/blog".to_string(),
            trust: SourceTrust::TrustedIncidentReport,
        },
    )
    .unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].source_trust, SourceTrust::TrustedIncidentReport);
    assert_eq!(items[0].source, SourceKind::VendorRss);
    assert!(items[0].title.contains("TanStack Start"));
    assert_eq!(
        items[0].source_url.as_deref(),
        Some("https://socket.dev/blog/tanstack-start-package-compromised")
    );
    assert_eq!(items[0].published_at, Some(published_at));
}

#[test]
fn trusted_incident_rss_feed_skips_entries_older_than_window() {
    let old_published = timestamp_rfc3339(now_unix() - 3 * 24 * 60 * 60);
    let fresh_published = timestamp_rfc3339(now_unix() - 60 * 60);
    let feed = r#"
        <feed>
          <entry>
            <title>Old npm package compromised</title>
            <link rel="alternate" href="https://socket.dev/blog/old-package-compromised"/>
            <published>OLD_PUBLISHED</published>
            <summary>Attackers published a malicious package release that stole GitHub tokens.</summary>
          </entry>
          <entry>
            <title>Fresh npm package compromised</title>
            <link rel="alternate" href="https://socket.dev/blog/fresh-package-compromised"/>
            <published>FRESH_PUBLISHED</published>
            <summary>Attackers published a malicious package release that stole GitHub tokens.</summary>
          </entry>
        </feed>
    "#
    .replace("OLD_PUBLISHED", &old_published)
    .replace("FRESH_PUBLISHED", &fresh_published);

    let items = parse_incident_feed(
        &feed,
        &IncidentFeed {
            name: "Socket.dev".to_string(),
            url: "https://socket.dev/api/blog/feed.atom".to_string(),
            trust: SourceTrust::TrustedIncidentReport,
        },
    )
    .unwrap();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Fresh npm package compromised");
}

#[test]
fn trusted_incident_rss_feed_rejects_product_and_how_to_posts() {
    let feed = r#"
        <feed>
          <entry>
            <title>Introducing the NPM Package Cooldown Check</title>
            <link rel="alternate" href="https://socket.dev/blog/introducing-npm-package-cooldown-check"/>
            <summary>We’re excited to announce a feature that helps teams block newly released dependencies while still allowing emergency fixes.</summary>
          </entry>
          <entry>
            <title>Securing Google Gemini in GitHub Actions with Harden-Runner</title>
            <link rel="alternate" href="https://www.stepsecurity.io/blog/secure-gemini-github-actions"/>
            <summary>Learn how to secure Google Gemini in GitHub Actions with runtime monitoring for CI/CD security.</summary>
          </entry>
        </feed>
    "#;

    let items = parse_incident_feed(
        feed,
        &IncidentFeed {
            name: "Socket.dev".to_string(),
            url: "https://socket.dev/api/blog/feed.atom".to_string(),
            trust: SourceTrust::TrustedIncidentReport,
        },
    )
    .unwrap();

    assert!(items.is_empty());
}
