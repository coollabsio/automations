mod common;
use common::*;

#[test]
fn event_features_include_lane_source_impact_and_exploration_context() {
    let event = sample_event();
    let features = event_to_features(&event, 16_384);

    assert!(!features.is_empty());
    assert_eq!(features, event_to_features(&event, 16_384));
}

#[test]
fn ingest_merges_multiple_sources_for_same_canonical_advisory() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let cfg = Config::default_for_test();
    let model = Model::new(16_384, 0.03, 0.00001);

    let mut nvd = sample_advisory();
    nvd.source = SourceKind::Nvd;
    nvd.title = "NGINX JavaScript RCE Vulnerability".to_string();
    nvd.summary = Some("NGINX JavaScript contains an RCE vulnerability.".to_string());
    nvd.description = Some("NVD description.".to_string());
    nvd.cvss_score = Some(9.1);
    nvd.known_exploited = false;
    nvd.normalized_json = json!({
        "affected_versions": ["Affects NGINX JavaScript `0.9.4 - 0.9.8`"]
    });

    let mut ghsa = sample_advisory();
    ghsa.source = SourceKind::Github;
    ghsa.title = "njs heap buffer overflow".to_string();
    ghsa.summary = Some("njs heap buffer overflow in ngx_http_js_module.".to_string());
    ghsa.description = Some("GitHub advisory description with package details.".to_string());
    ghsa.cvss_score = Some(8.4);
    ghsa.known_exploited = true;
    ghsa.ghsa_id = Some("GHSA-1111-2222-3333".to_string());
    ghsa.package_name = Some("njs".to_string());
    ghsa.normalized_json = json!({
        "patched_versions": ["Fixed in njs `0.9.9`"]
    });

    ingest_advisory(&db, &nvd, &model, &cfg).unwrap();
    ingest_advisory(&db, &ghsa, &model, &cfg).unwrap();

    let merged = db.advisory("CVE-2026-12345").unwrap().unwrap();
    assert_eq!(merged.cvss_score, Some(9.1));
    assert!(merged.known_exploited);
    assert_eq!(merged.ghsa_id.as_deref(), Some("GHSA-1111-2222-3333"));
    assert_eq!(merged.package_name.as_deref(), Some("njs"));
    assert_eq!(
        merged.normalized_json["affected_versions"][0],
        "Affects NGINX JavaScript `0.9.4 - 0.9.8`"
    );
    assert_eq!(
        merged.normalized_json["patched_versions"][0],
        "Fixed in njs `0.9.9`"
    );
    assert_eq!(merged.normalized_json["sources"][0], "nvd");
    assert_eq!(merged.normalized_json["sources"][1], "github");
}

#[test]
fn ingest_prefers_github_range_and_patch_versions_over_osv_exact_version_list() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let cfg = Config::default_for_test();
    let model = Model::new(16_384, 0.03, 0.00001);

    let osv_item = osv::parse_vulnerability(&json!({
        "id": "GHSA-jg62-j5h6-8mpq",
        "aliases": ["CVE-2026-20001"],
        "summary": "Nezha Monitoring: Unbounded WebSocket Streams - Resource Exhaustion DoS",
        "details": "Nezha Monitoring has a resource exhaustion vulnerability.",
        "database_specific": {"severity": "HIGH"},
        "affected": [{
            "package": {"ecosystem": "Go", "name": "github.com/nezhahq/nezha"},
            "versions": ["1.0.0", "2.2.0"]
        }],
        "references": [{"url": "https://github.com/advisories/GHSA-jg62-j5h6-8mpq"}]
    }))
    .unwrap();
    let ghsa_item = github_advisories::parse_advisory(&json!({
        "ghsa_id": "GHSA-jg62-j5h6-8mpq",
        "cve_id": "CVE-2026-20001",
        "summary": "Nezha Monitoring: Unbounded WebSocket Streams - Resource Exhaustion DoS",
        "description": "Nezha Monitoring has a resource exhaustion vulnerability.",
        "severity": "high",
        "html_url": "https://github.com/advisories/GHSA-jg62-j5h6-8mpq",
        "published_at": "2026-06-26T00:00:00Z",
        "updated_at": "2026-06-26T01:00:00Z",
        "vulnerabilities": [{
            "package": {"ecosystem": "Go", "name": "github.com/nezhahq/nezha"},
            "vulnerable_version_range": ">= 1.0.0, < 2.2.0",
            "first_patched_version": {"identifier": "2.2.0"}
        }]
    }))
    .unwrap();

    ingest_advisory(&db, &osv_item, &model, &cfg).unwrap();
    ingest_advisory(&db, &ghsa_item, &model, &cfg).unwrap();

    let merged = db.advisory("CVE-2026-20001").unwrap().unwrap();
    assert_eq!(
        merged.normalized_json["affected_versions"][0],
        "Affects github.com/nezhahq/nezha `>= 1.0.0, < 2.2.0`"
    );
    assert_eq!(
        merged.normalized_json["patched_versions"][0],
        "Fixed in github.com/nezhahq/nezha `2.2.0`"
    );

    let event = db
        .security_events_ready_to_post("main", 0.0, None, 10)
        .unwrap()
        .into_iter()
        .find(|event| event.cve_id.as_deref() == Some("CVE-2026-20001"))
        .unwrap();
    assert_eq!(
        event.affected_versions[0],
        "Affects github.com/nezhahq/nezha `>= 1.0.0, < 2.2.0`"
    );
    assert_eq!(
        event.patched_versions[0],
        "Fixed in github.com/nezhahq/nezha `2.2.0`"
    );
}

#[test]
fn github_advisory_parser_handles_string_patch_versions_and_cleans_exact_range_lists() {
    let ghsa_item = github_advisories::parse_advisory(&json!({
        "ghsa_id": "GHSA-jg62-j5h6-8mpq",
        "cve_id": "CVE-2026-53522",
        "summary": "Nezha Monitoring: Unbounded WebSocket Streams - Resource Exhaustion DoS",
        "description": "## 1. Description\n\nThe Nezha dashboard exposes two endpoints that create long-lived WebSocket streams to monitored agents.\n\n## 2. Impact\n\nDashboard memory exhaustion.",
        "severity": "medium",
        "html_url": "https://github.com/advisories/GHSA-jg62-j5h6-8mpq",
        "published_at": "2026-06-26T23:04:18Z",
        "updated_at": "2026-06-26T23:04:18Z",
        "vulnerabilities": [{
            "package": {"ecosystem": "go", "name": "github.com/nezhahq/nezha"},
            "vulnerable_version_range": "= 1.0.0, 2.2.0",
            "first_patched_version": "2.2.0"
        }]
    }))
    .unwrap();

    assert_eq!(
        ghsa_item.normalized_json["affected_versions"][0],
        "Affects github.com/nezhahq/nezha `>= 1.0.0, < 2.2.0`"
    );
    assert_eq!(
        ghsa_item.normalized_json["patched_versions"][0],
        "Fixed in github.com/nezhahq/nezha `2.2.0`"
    );
    assert_eq!(
        ghsa_item.summary.as_deref(),
        Some(
            "The Nezha dashboard exposes two endpoints that create long-lived WebSocket streams to monitored agents."
        )
    );
}

#[test]
fn github_advisory_parser_groups_multiple_ranges_for_same_package() {
    let ghsa_item = github_advisories::parse_advisory(&json!({
        "ghsa_id": "GHSA-q6xx-5yr8-p898",
        "cve_id": "CVE-2026-42010",
        "summary": "CVE-2026-42010",
        "description": "A flaw was found in gnutls.",
        "severity": "high",
        "html_url": "https://github.com/advisories/GHSA-q6xx-5yr8-p898",
        "published_at": "2026-06-26T23:04:18Z",
        "updated_at": "2026-06-26T23:04:18Z",
        "vulnerabilities": [
            {
                "package": {"ecosystem": "go", "name": "github.com/nezhahq/nezha"},
                "vulnerable_version_range": "= 1.14.13, = 1.14.14",
                "first_patched_version": null
            },
            {
                "package": {"ecosystem": "go", "name": "github.com/nezhahq/nezha"},
                "vulnerable_version_range": "= 2.0.0, = 2.0.9",
                "first_patched_version": "2.0.10"
            }
        ]
    }))
    .unwrap();

    assert_eq!(
        ghsa_item.normalized_json["affected_versions"][0],
        "Affects github.com/nezhahq/nezha `1.14.13 - 1.14.14`, `2.0.0 - 2.0.9`"
    );
    assert_eq!(
        ghsa_item.normalized_json["patched_versions"][0],
        "Fixed in github.com/nezhahq/nezha `2.0.10`"
    );
}

#[test]
fn discord_event_message_does_not_repeat_github_title_as_description() {
    let ghsa_item = github_advisories::parse_advisory(&json!({
        "ghsa_id": "GHSA-jg62-j5h6-8mpq",
        "cve_id": "CVE-2026-53522",
        "summary": "Nezha Monitoring: Unbounded WebSocket Streams - Resource Exhaustion DoS",
        "description": "## 1. Description\n\nThe Nezha dashboard exposes two endpoints that create long-lived WebSocket streams to monitored agents.",
        "severity": "medium",
        "html_url": "https://github.com/advisories/GHSA-jg62-j5h6-8mpq",
        "published_at": "2026-06-26T23:04:18Z",
        "updated_at": "2026-06-26T23:04:18Z",
        "vulnerabilities": [{
            "package": {"ecosystem": "go", "name": "github.com/nezhahq/nezha"},
            "vulnerable_version_range": ">= 1.0.0, < 2.2.0",
            "first_patched_version": "2.2.0"
        }]
    }))
    .unwrap();
    let event = evidence_to_event(&advisory_to_evidence(&ghsa_item));

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Nezha Monitoring: Unbounded WebSocket Streams"));
    assert!(!content.contains(
        "\nNezha Monitoring: Unbounded `WebSocket` Streams - Resource Exhaustion `DoS`\n"
    ));
    assert!(content.contains("The Nezha dashboard exposes two endpoints"));
    assert!(content.contains("Fixed in github.com/nezhahq/nezha `2.2.0`"));
}

#[test]
fn ingest_creates_review_events_only_for_editorially_relevant_advisories() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let cfg = Config::default_for_test();
    let model = Model::new(16_384, 0.03, 0.00001);

    let mut noisy = sample_advisory();
    noisy.advisory_id = "CVE-2026-99990".to_string();
    noisy.canonical_id = Some("CVE-2026-99990".to_string());
    noisy.cve_id = Some("CVE-2026-99990".to_string());
    noisy.source = SourceKind::Nvd;
    noisy.vendor = None;
    noisy.product = Some("random-npm-helper".to_string());
    noisy.package_name = Some("random-npm-helper".to_string());
    noisy.ecosystem = Some("npm".to_string());
    noisy.title = "random-npm-helper Cross-Site Scripting Vulnerability".to_string();
    noisy.summary = Some("A medium severity XSS vulnerability was disclosed.".to_string());
    noisy.description = noisy.summary.clone();
    noisy.cvss_score = Some(5.4);
    noisy.known_exploited = false;

    let mut important_nvd = sample_advisory();
    important_nvd.advisory_id = "CVE-2026-99991".to_string();
    important_nvd.canonical_id = Some("CVE-2026-99991".to_string());
    important_nvd.cve_id = Some("CVE-2026-99991".to_string());
    important_nvd.source = SourceKind::Nvd;
    important_nvd.vendor = Some("NGINX".to_string());
    important_nvd.product = Some("NGINX".to_string());
    important_nvd.title = "NGINX Remote Code Execution Vulnerability".to_string();
    important_nvd.summary =
        Some("A heap buffer overflow may allow remote code execution.".to_string());
    important_nvd.cvss_score = Some(9.8);
    important_nvd.known_exploited = false;
    important_nvd.source_url = Some("https://nvd.nist.gov/vuln/detail/CVE-2026-99991".to_string());

    let mut important_github = important_nvd.clone();
    important_github.source = SourceKind::Github;
    important_github.ghsa_id = Some("GHSA-nginx-rce-99991".to_string());
    important_github.source_url =
        Some("https://github.com/advisories/GHSA-nginx-rce-99991".to_string());

    ingest_advisory(&db, &noisy, &model, &cfg).unwrap();
    ingest_advisory(&db, &important_nvd, &model, &cfg).unwrap();

    let held = db
        .security_events_ready_to_post("main", cfg.scoring.review_post_threshold, None, 10)
        .unwrap();
    assert!(held.is_empty());

    ingest_advisory(&db, &important_github, &model, &cfg).unwrap();

    let ready = db
        .security_events_ready_to_post("main", cfg.scoring.review_post_threshold, None, 10)
        .unwrap();
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].cve_id.as_deref(), Some("CVE-2026-99991"));
    assert_eq!(ready[0].lane, EventLane::CriticalVulnerability);
    assert_eq!(ready[0].evidence.len(), 2);
}

#[test]
fn ingest_rejects_obscure_research_incidents_even_after_another_source_confirms() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let cfg = Config::default_for_test();
    let model = Model::new(16_384, 0.03, 0.00001);

    let first = EventEvidence {
        evidence_id: "evidence:research:odd-ci-compromise".to_string(),
        source: SourceKind::VendorRss,
        source_trust: SourceTrust::ResearchBlog,
        source_url: Some("https://research.example/odd-ci-compromise".to_string()),
        external_id: Some("odd-ci-compromise".to_string()),
        title: "Small CI helper package attempts credential theft".to_string(),
        summary: Some(
            "A malicious package used postinstall execution to steal GitHub tokens.".to_string(),
        ),
        cve_id: None,
        ghsa_id: None,
        osv_id: None,
        packages: vec!["tiny-ci-helper".to_string()],
        products: Vec::new(),
        ecosystems: vec!["npm".to_string()],
        affected_versions: vec!["tiny-ci-helper 1.4.2".to_string()],
        patched_versions: Vec::new(),
        published_at: Some(1_780_000_000),
        raw_json: json!({}),
    };
    let mut second = first.clone();
    second.evidence_id = "evidence:another-research:odd-ci-compromise".to_string();
    second.source_url = Some("https://another-research.example/odd-ci-compromise".to_string());

    ingest_event_evidence_with_exploration(&db, &first, &model, &cfg, 0).unwrap();
    let held = db
        .security_events_ready_to_post("main", cfg.scoring.review_post_threshold, None, 10)
        .unwrap();
    assert!(held.is_empty());

    ingest_event_evidence_with_exploration(&db, &second, &model, &cfg, 0).unwrap();
    let ready = db
        .security_events_ready_to_post("main", cfg.scoring.review_post_threshold, None, 10)
        .unwrap();
    assert!(ready.is_empty());
}
