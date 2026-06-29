mod common;
use common::*;

#[test]
fn scoring_features_and_model_are_stable() {
    let mut advisory = sample_advisory();
    advisory.vendor = Some("NGINX".to_string());
    advisory.product = Some("NGINX JavaScript (njs)".to_string());
    advisory.title = "NGINX JavaScript Remote Code Execution".to_string();
    let tokens = tokenize("Remote code execution in OpenSSL, and the server.");
    assert!(tokens.contains(&"remote".to_string()));
    assert!(!tokens.contains(&"and".to_string()));

    let features = advisory_to_features(&advisory, 16_384);
    assert!(!features.is_empty());
    assert_eq!(features, advisory_to_features(&advisory, 16_384));

    let cfg = Config::default_for_test();
    assert!(rule_score(&advisory, &cfg) >= 0.8);

    let mut model = Model::new(16_384, 0.03, 0.00001);
    let before = model.predict(&features);
    model.train_one(&features, 1.0, 1.0);
    let after = model.predict(&features);
    assert!(after > before);

    let blob = model.to_blob();
    let restored = Model::from_blob(&blob, 0.03, 0.00001).unwrap();
    assert_eq!(restored.n_features(), 16_384);
    assert!((restored.bias - model.bias).abs() < f32::EPSILON);
}

#[test]
fn scoring_prioritizes_self_hosted_software() {
    let cfg = Config::default_for_test();
    let mut nginx = sample_advisory();
    nginx.vendor = Some("NGINX".to_string());
    nginx.product = Some("NGINX JavaScript (njs)".to_string());
    nginx.title = "NGINX JavaScript Remote Code Execution Vulnerability".to_string();
    nginx.summary =
        Some("NGINX JavaScript contains a heap buffer overflow in ngx_http_js_module.".to_string());
    nginx.description = Some(
        "A remote attacker may crash workers or execute code under specific conditions."
            .to_string(),
    );
    assert!(rule_score(&nginx, &cfg) >= cfg.scoring.main_post_threshold);

    let mut browser = sample_advisory();
    browser.vendor = Some("Microsoft".to_string());
    browser.product = Some("Internet Explorer".to_string());
    browser.title = "Microsoft Internet Explorer Privilege Escalation Vulnerability".to_string();
    browser.summary = Some(
        "A privilege escalation vulnerability exists in Internet Explorer cross-domain policies."
            .to_string(),
    );
    browser.description =
        Some("An attacker could access information through a client browser flaw.".to_string());
    browser.known_exploited = true;
    browser.cvss_score = Some(9.8);
    assert!(rule_score(&browser, &cfg) < cfg.scoring.review_post_threshold);

    let mut sharepoint = sample_advisory();
    sharepoint.vendor = Some("Microsoft".to_string());
    sharepoint.product = Some("SharePoint".to_string());
    sharepoint.title = "Microsoft SharePoint Remote Code Execution Vulnerability".to_string();
    sharepoint.summary = Some(
        "Microsoft SharePoint fails to check source markup in an application package.".to_string(),
    );
    sharepoint.known_exploited = true;
    sharepoint.cvss_score = Some(9.8);
    assert!(rule_score(&sharepoint, &cfg) < cfg.scoring.review_post_threshold);
}
