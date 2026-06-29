mod common;
use common::*;

#[test]
fn nvd_only_critical_popular_vulnerabilities_wait_for_corroboration() {
    let cfg = Config::default_for_test();
    let mut advisory = sample_advisory();
    advisory.source = SourceKind::Nvd;
    advisory.vendor = Some("NGINX".to_string());
    advisory.product = Some("NGINX".to_string());
    advisory.title = "NGINX Remote Code Execution Vulnerability".to_string();
    advisory.summary = Some("A heap buffer overflow may allow remote code execution.".to_string());
    advisory.known_exploited = false;

    let evidence = advisory_to_evidence(&advisory);
    let event = evidence_to_event(&evidence);
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.lane, EventLane::CriticalVulnerability);
    assert_eq!(event.impact, EventImpact::RemoteCodeExecution);
    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("corroboration"));
}

#[test]
fn known_exploited_major_surface_vulnerabilities_enter_review() {
    let cfg = Config::default_for_test();
    let mut advisory = sample_advisory();
    advisory.vendor = Some("NGINX".to_string());
    advisory.product = Some("NGINX".to_string());
    advisory.title = "NGINX Remote Code Execution Vulnerability".to_string();

    let evidence = advisory_to_evidence(&advisory);
    let event = evidence_to_event(&evidence);
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.lane, EventLane::CriticalVulnerability);
    assert_eq!(event.impact, EventImpact::RemoteCodeExecution);
    assert_eq!(decision.action, DecisionAction::Review);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("known exploited"));
}

#[test]
fn known_exploited_obscure_vulnerabilities_are_rejected() {
    let cfg = Config::default_for_test();
    let mut advisory = sample_advisory();
    advisory.vendor = Some("Small Vendor".to_string());
    advisory.product = Some("tiny-admin-widget".to_string());
    advisory.package_name = Some("tiny-admin-widget".to_string());
    advisory.title = "tiny-admin-widget Remote Code Execution Vulnerability".to_string();
    advisory.summary = Some("A remote code execution flaw is listed as exploited.".to_string());
    advisory.known_exploited = true;

    let event = evidence_to_event(&advisory_to_evidence(&advisory));
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.impact, EventImpact::RemoteCodeExecution);
    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("not a major surface"));
}

#[test]
fn github_only_popular_vulnerabilities_wait_for_corroboration() {
    let cfg = Config::default_for_test();
    let mut advisory = sample_advisory();
    advisory.source = SourceKind::Github;
    advisory.known_exploited = false;
    advisory.vendor = None;
    advisory.product = Some("NGINX".to_string());
    advisory.package_name = Some("nginx".to_string());
    advisory.title = "NGINX Remote Code Execution Vulnerability".to_string();
    advisory.summary = Some("A heap buffer overflow may allow remote code execution.".to_string());
    advisory.source_url = Some("https://github.com/advisories/GHSA-nginx-rce".to_string());

    let event = evidence_to_event(&advisory_to_evidence(&advisory));
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.impact, EventImpact::RemoteCodeExecution);
    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(decision.reason.contains("corroboration"));
}

#[test]
fn vendor_only_critical_major_surface_vulnerabilities_wait_for_second_domain() {
    let cfg = Config::default_for_test();
    let evidence = critical_nginx_evidence(
        "evidence:vendor:nginx-rce",
        SourceKind::VendorRss,
        "https://nginx.org/en/security_advisories/nginx-rce.html",
        SourceTrust::Vendor,
    );
    let event = evidence_to_event(&evidence);
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.impact, EventImpact::RemoteCodeExecution);
    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(decision.reason.contains("2 source domains"));
}

#[test]
fn two_domain_critical_major_surface_vulnerabilities_enter_review() {
    let cfg = Config::default_for_test();
    let first = critical_nginx_evidence(
        "evidence:nvd:nginx-rce",
        SourceKind::Nvd,
        "https://nvd.nist.gov/vuln/detail/CVE-2026-77777",
        SourceTrust::Enrichment,
    );
    let second = critical_nginx_evidence(
        "evidence:vendor:nginx-rce",
        SourceKind::VendorRss,
        "https://nginx.org/en/security_advisories/nginx-rce.html",
        SourceTrust::Vendor,
    );
    let mut event = evidence_to_event(&first);
    event.evidence.push(second);

    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Review);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("community relevance"));
}

#[test]
fn same_domain_critical_major_surface_vulnerabilities_wait_for_corroboration() {
    let cfg = Config::default_for_test();
    let first = critical_nginx_evidence(
        "evidence:nvd:nginx-rce",
        SourceKind::Nvd,
        "https://nvd.nist.gov/vuln/detail/CVE-2026-77777",
        SourceTrust::Enrichment,
    );
    let second = critical_nginx_evidence(
        "evidence:nvd-reference:nginx-rce",
        SourceKind::Nvd,
        "https://nvd.nist.gov/vuln/detail/CVE-2026-77777#references",
        SourceTrust::ResearchBlog,
    );
    let mut event = evidence_to_event(&first);
    event.evidence.push(second);

    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(decision.reason.contains("2 source domains"));
}

#[test]
fn nvd_only_low_context_package_vulnerabilities_are_rejected() {
    let cfg = Config::default_for_test();
    let mut advisory = sample_advisory();
    advisory.source = SourceKind::Nvd;
    advisory.vendor = None;
    advisory.product = Some("random-npm-helper".to_string());
    advisory.package_name = Some("random-npm-helper".to_string());
    advisory.ecosystem = Some("npm".to_string());
    advisory.title = "random-npm-helper Cross-Site Scripting Vulnerability".to_string();
    advisory.summary = Some("A medium severity XSS vulnerability was disclosed.".to_string());
    advisory.description = advisory.summary.clone();
    advisory.cvss_score = Some(5.4);
    advisory.known_exploited = false;

    let event = evidence_to_event(&advisory_to_evidence(&advisory));
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(decision.reason.contains("no high-impact signal"));
}

#[test]
fn trusted_supply_chain_reports_enter_review_even_without_cve() {
    let cfg = Config::default_for_test();
    let event = sample_event();
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Review);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("trusted incident report"));
}

#[test]
fn trusted_supply_chain_reports_for_obscure_packages_are_rejected() {
    let cfg = Config::default_for_test();
    let evidence = EventEvidence {
        evidence_id: "evidence:socket:tiny-ci-helper-compromise".to_string(),
        source: SourceKind::VendorRss,
        source_trust: SourceTrust::TrustedIncidentReport,
        source_url: Some("https://socket.dev/blog/tiny-ci-helper-compromise".to_string()),
        external_id: Some("tiny-ci-helper-compromise".to_string()),
        title: "tiny-ci-helper package compromise".to_string(),
        summary: Some(
            "A compromised npm package release attempted to steal developer credentials."
                .to_string(),
        ),
        cve_id: None,
        ghsa_id: None,
        osv_id: None,
        packages: vec!["tiny-ci-helper".to_string()],
        products: Vec::new(),
        ecosystems: vec!["npm".to_string()],
        affected_versions: vec!["tiny-ci-helper compromised release".to_string()],
        patched_versions: Vec::new(),
        published_at: Some(1_780_000_000),
        raw_json: json!({}),
    };
    let event = evidence_to_event(&evidence);
    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(event.lane, EventLane::SupplyChainIncident);
    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(decision.reason.contains("not a major surface"));
}

#[test]
fn single_source_research_supply_chain_items_wait_for_corroboration() {
    let cfg = Config::default_for_test();
    let evidence = EventEvidence {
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
    let event = evidence_to_event(&evidence);

    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("not a major surface"));
}

fn critical_nginx_evidence(
    evidence_id: &str,
    source: SourceKind,
    source_url: &str,
    source_trust: SourceTrust,
) -> EventEvidence {
    EventEvidence {
        evidence_id: evidence_id.to_string(),
        source,
        source_trust,
        source_url: Some(source_url.to_string()),
        external_id: Some("CVE-2026-77777".to_string()),
        title: "NGINX Remote Code Execution Vulnerability".to_string(),
        summary: Some("A remote code execution flaw affects NGINX.".to_string()),
        cve_id: Some("CVE-2026-77777".to_string()),
        ghsa_id: None,
        osv_id: None,
        packages: Vec::new(),
        products: vec!["NGINX".to_string()],
        ecosystems: Vec::new(),
        affected_versions: Vec::new(),
        patched_versions: Vec::new(),
        published_at: Some(1_780_000_000),
        raw_json: json!({}),
    }
}

#[test]
fn two_source_popular_research_supply_chain_items_enter_review() {
    let cfg = Config::default_for_test();
    let first_evidence = EventEvidence {
        evidence_id: "evidence:research:tanstack-start-compromise".to_string(),
        source: SourceKind::VendorRss,
        source_trust: SourceTrust::ResearchBlog,
        source_url: Some("https://research.example/tanstack-start-compromise".to_string()),
        external_id: Some("tanstack-start-compromise".to_string()),
        title: "TanStack Start package attempts credential theft".to_string(),
        summary: Some(
            "A malicious package used postinstall execution to steal GitHub tokens.".to_string(),
        ),
        cve_id: None,
        ghsa_id: None,
        osv_id: None,
        packages: vec!["@tanstack/start".to_string()],
        products: vec!["TanStack Start".to_string()],
        ecosystems: vec!["npm".to_string()],
        affected_versions: vec!["@tanstack/start 1.4.2".to_string()],
        patched_versions: Vec::new(),
        published_at: Some(1_780_000_000),
        raw_json: json!({}),
    };
    let mut second_evidence = first_evidence.clone();
    second_evidence.evidence_id = "evidence:research-two:tanstack-start-compromise".to_string();
    second_evidence.source_url =
        Some("https://another-research.example/tanstack-start-compromise".to_string());
    let mut event = evidence_to_event(&first_evidence);
    event.evidence.push(second_evidence);

    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Review);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("watched project"));
}

#[test]
fn two_source_obscure_research_supply_chain_items_are_rejected() {
    let cfg = Config::default_for_test();
    let first_evidence = EventEvidence {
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
    let mut second_evidence = first_evidence.clone();
    second_evidence.evidence_id = "evidence:research-two:odd-ci-compromise".to_string();
    second_evidence.source_url =
        Some("https://another-research.example/odd-ci-compromise".to_string());
    let mut event = evidence_to_event(&first_evidence);
    event.evidence.push(second_evidence);

    let decision = decide_event(&event, &cfg, 0, 0.5);

    assert_eq!(decision.action, DecisionAction::Reject);
    assert!(!decision.exploration);
    assert!(decision.reason.contains("not a major surface"));
}
