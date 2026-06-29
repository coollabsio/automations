use serde_json::Value;

pub fn with_version_lines(
    mut item: Value,
    affected_versions: Vec<String>,
    patched_versions: Vec<String>,
) -> Value {
    if !affected_versions.is_empty() {
        item["affected_versions"] = serde_json::json!(affected_versions);
    }
    if !patched_versions.is_empty() {
        item["patched_versions"] = serde_json::json!(patched_versions);
    }
    item
}

pub fn github_versions(item: &Value) -> (Vec<String>, Vec<String>) {
    let mut packages: Vec<GithubPackageVersions> = Vec::new();
    for vuln in item["vulnerabilities"].as_array().into_iter().flatten() {
        let package = vuln["package"]["name"].as_str().unwrap_or("package");
        let fixed_version = github_fixed_version(vuln);
        let package_versions = github_package_versions(&mut packages, package);
        if let Some(range) = vuln["vulnerable_version_range"].as_str() {
            package_versions
                .affected
                .push(normalize_github_range(range, fixed_version));
        }
        if let Some(version) = fixed_version {
            package_versions.patched.push(version.to_string());
        }
    }
    let mut affected = packages
        .iter_mut()
        .filter_map(|package| {
            dedup(&mut package.affected);
            if package.affected.is_empty() {
                None
            } else {
                Some(format!(
                    "Affects {} {}",
                    package.name,
                    inline_versions(&package.affected)
                ))
            }
        })
        .collect::<Vec<_>>();
    let mut patched = packages
        .iter_mut()
        .filter_map(|package| {
            dedup(&mut package.patched);
            if package.patched.is_empty() {
                None
            } else {
                Some(format!(
                    "Fixed in {} {}",
                    package.name,
                    inline_versions(&package.patched)
                ))
            }
        })
        .collect::<Vec<_>>();
    dedup(&mut affected);
    dedup(&mut patched);
    (affected, patched)
}

struct GithubPackageVersions {
    name: String,
    affected: Vec<String>,
    patched: Vec<String>,
}

fn github_package_versions<'a>(
    packages: &'a mut Vec<GithubPackageVersions>,
    package: &str,
) -> &'a mut GithubPackageVersions {
    if let Some(index) = packages.iter().position(|item| item.name == package) {
        &mut packages[index]
    } else {
        packages.push(GithubPackageVersions {
            name: package.to_string(),
            affected: Vec::new(),
            patched: Vec::new(),
        });
        packages
            .last_mut()
            .expect("just pushed package version group")
    }
}

fn inline_versions(versions: &[String]) -> String {
    versions
        .iter()
        .map(|version| format!("`{version}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn github_fixed_version(vuln: &Value) -> Option<&str> {
    vuln["first_patched_version"]
        .as_str()
        .or_else(|| vuln["first_patched_version"]["identifier"].as_str())
}

fn normalize_github_range(range: &str, fixed_version: Option<&str>) -> String {
    let trimmed = range.trim();
    let exact_versions = exact_github_versions(trimmed);
    if exact_versions.len() > 1 {
        return format!(
            "{} - {}",
            exact_versions.first().unwrap(),
            exact_versions.last().unwrap()
        );
    }
    if exact_versions.len() == 1 {
        return exact_versions[0].clone();
    }
    if let Some(fixed_version) = fixed_version
        && let Some(rest) = trimmed.strip_prefix('=')
    {
        let versions = rest
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        if let Some(first_version) = versions.first() {
            return format!(">= {first_version}, < {fixed_version}");
        }
    }
    trimmed.to_string()
}

fn exact_github_versions(range: &str) -> Vec<String> {
    let versions = range
        .split(',')
        .map(str::trim)
        .filter_map(|part| part.strip_prefix('=').map(str::trim))
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    if versions.len()
        == range
            .split(',')
            .filter(|part| !part.trim().is_empty())
            .count()
    {
        versions
    } else {
        Vec::new()
    }
}

pub fn osv_versions(item: &Value) -> (Vec<String>, Vec<String>) {
    let mut affected = Vec::new();
    let mut patched = Vec::new();
    for entry in item["affected"].as_array().into_iter().flatten() {
        let package = entry["package"]["name"].as_str().unwrap_or("package");
        for range in entry["ranges"].as_array().into_iter().flatten() {
            let mut introduced = None;
            for event in range["events"].as_array().into_iter().flatten() {
                if let Some(version) = event["introduced"].as_str() {
                    introduced = Some(version);
                    affected.push(format!("Affects {package} from `{version}`"));
                }
                if let Some(version) = event["fixed"].as_str() {
                    patched.push(format!("Fixed in {package} `{version}`"));
                }
                if let Some(version) = event["last_affected"].as_str() {
                    if let Some(start) = introduced {
                        affected.push(format!(
                            "Affects {package} from `{start}` through `{version}`"
                        ));
                    } else {
                        affected.push(format!("Affects {package} through `{version}`"));
                    }
                }
            }
        }
        for version in entry["versions"].as_array().into_iter().flatten() {
            if let Some(version) = version.as_str() {
                affected.push(format!("Affects {package} `{version}`"));
            }
        }
    }
    dedup(&mut affected);
    dedup(&mut patched);
    (affected, patched)
}

pub fn nvd_versions(cve: &Value) -> Vec<String> {
    let mut affected = Vec::new();
    for configuration in cve["configurations"].as_array().into_iter().flatten() {
        collect_nvd_nodes(&configuration["nodes"], &mut affected);
    }
    dedup(&mut affected);
    affected
}

fn collect_nvd_nodes(nodes: &Value, affected: &mut Vec<String>) {
    for node in nodes.as_array().into_iter().flatten() {
        for cpe in node["cpeMatch"].as_array().into_iter().flatten() {
            if cpe["vulnerable"].as_bool() != Some(true) {
                continue;
            }
            let criteria = cpe["criteria"].as_str().unwrap_or("affected CPE");
            affected.push(nvd_cpe_line(criteria, cpe));
        }
        collect_nvd_nodes(&node["children"], affected);
    }
}

fn nvd_cpe_line(criteria: &str, cpe: &Value) -> String {
    let start_including = cpe["versionStartIncluding"].as_str();
    let start_excluding = cpe["versionStartExcluding"].as_str();
    let end_including = cpe["versionEndIncluding"].as_str();
    let end_excluding = cpe["versionEndExcluding"].as_str();
    let subject = readable_cpe_name(criteria).unwrap_or_else(|| "affected software".to_string());
    let mut line = format!("Affects {subject}");
    if let Some(start) = start_including {
        line.push_str(&format!(" from `{start}`"));
    } else if let Some(start) = start_excluding {
        line.push_str(&format!(" after `{start}`"));
    }
    if let Some(end) = end_including {
        line.push_str(&format!(" through `{end}`"));
    } else if let Some(end) = end_excluding {
        line.push_str(&format!(" before `{end}`"));
    }
    line
}

pub fn readable_version_line(line: &str) -> String {
    let Some(cpe_start) = line.find("cpe:2.3:") else {
        return line.to_string();
    };
    let cpe_end = line[cpe_start..]
        .find(|ch: char| ch == '`' || ch.is_whitespace())
        .map(|offset| cpe_start + offset)
        .unwrap_or(line.len());
    let cpe = &line[cpe_start..cpe_end];
    let Some(readable) = readable_cpe_name(cpe) else {
        return line.to_string();
    };
    let replace_start = if cpe_start > 0 && line.as_bytes()[cpe_start - 1] == b'`' {
        cpe_start - 1
    } else {
        cpe_start
    };
    let replace_end = if line.as_bytes().get(cpe_end) == Some(&b'`') {
        cpe_end + 1
    } else {
        cpe_end
    };
    format!(
        "{}{}{}",
        &line[..replace_start],
        readable,
        &line[replace_end..]
    )
}

fn readable_cpe_name(criteria: &str) -> Option<String> {
    let fields = cpe23_fields(criteria)?;
    let vendor = fields.get(1).and_then(|value| humanize_cpe_field(value));
    let product = fields.get(2).and_then(|value| humanize_cpe_field(value))?;
    let version = fields.get(3).and_then(|value| humanize_cpe_field(value));
    let mut label = match vendor {
        Some(vendor) if should_include_cpe_vendor(&vendor, &product) => {
            format!("{vendor} {product}")
        }
        _ => product,
    };
    if let Some(version) = version
        && !label
            .to_lowercase()
            .split_whitespace()
            .any(|part| part == version.to_lowercase())
    {
        label.push(' ');
        label.push_str(&version);
    }
    Some(label)
}

fn cpe23_fields(criteria: &str) -> Option<Vec<String>> {
    let rest = criteria.strip_prefix("cpe:2.3:")?;
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == ':' {
            fields.push(current);
            current = String::new();
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    (fields.len() >= 3).then_some(fields)
}

fn humanize_cpe_field(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || matches!(trimmed, "*" | "-") {
        return None;
    }
    let words = trimmed
        .replace(['_', '-'], " ")
        .split_whitespace()
        .map(humanize_word)
        .collect::<Vec<_>>();
    (!words.is_empty()).then(|| words.join(" "))
}

fn humanize_word(word: &str) -> String {
    let lower = word.to_lowercase();
    match lower.as_str() {
        "api" | "cpe" | "cve" | "http" | "https" | "json" | "rce" | "rest" | "sdk" | "sql"
        | "ssh" | "ssl" | "tls" | "ui" | "xml" | "xss" => lower.to_uppercase(),
        "ios" => "iOS".to_string(),
        "javascript" => "JavaScript".to_string(),
        "nginx" => "NGINX".to_string(),
        _ => {
            let mut chars = lower.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

fn should_include_cpe_vendor(vendor: &str, product: &str) -> bool {
    let vendor_lower = vendor.to_lowercase();
    if matches!(
        vendor_lower.as_str(),
        "broadcom" | "pivotal software" | "vmware"
    ) {
        return false;
    }
    !product.to_lowercase().split_whitespace().any(|word| {
        vendor_lower
            .split_whitespace()
            .any(|vendor_word| vendor_word == word)
    })
}

fn dedup(lines: &mut Vec<String>) {
    lines.sort();
    lines.dedup();
}
