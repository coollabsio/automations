//! Rule: the service-template JSON files under `templates/` are auto-generated
//! and must not be hand-edited (changes get overwritten on the next build).

use crate::checks::InlineFinding;
use crate::diff::added_lines;
use crate::github::ChangedFile;

const TEMPLATES_PREFIX: &str = "templates/";

/// A generated JSON file: any `.json` under `templates/` (e.g.
/// `templates/service-templates-latest.json`).
pub fn is_generated_json(path: &str) -> bool {
    path.starts_with(TEMPLATES_PREFIX) && path.ends_with(".json")
}

/// Flag any modification to a generated JSON file. Anchored to the file's first
/// added line so the inline comment lands on a line that's part of the diff.
pub fn check(files: &[ChangedFile]) -> Vec<InlineFinding> {
    let mut findings = Vec::new();
    for file in files {
        if !is_generated_json(&file.filename) || file.status == "removed" {
            continue;
        }
        let Some(patch) = &file.patch else { continue };
        let Some(first) = added_lines(patch).into_iter().next() else { continue };
        findings.push(InlineFinding {
            path: file.filename.clone(),
            line: first.new_line,
            body: format!(
                "`{}` is auto-generated — please don't edit it by hand. Your changes here will be \
                 overwritten when the templates are regenerated, so revert this change.",
                file.filename
            ),
            key: format!("generated-json:{}", file.filename),
        });
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, patch: Option<&str>) -> ChangedFile {
        ChangedFile {
            filename: name.to_string(),
            status: "modified".to_string(),
            patch: patch.map(|p| p.to_string()),
        }
    }

    #[test]
    fn detects_generated_json() {
        assert!(is_generated_json("templates/service-templates-latest.json"));
        assert!(is_generated_json("templates/sub/dir/x.json"));
        assert!(!is_generated_json("templates/compose/x.yaml"));
        assert!(!is_generated_json("src/x.json")); // outside templates/
    }

    #[test]
    fn flags_modified_json_at_first_added_line() {
        let patch = "@@ -1,2 +1,3 @@\n {\n+  \"new\": true,\n   \"x\": 1\n }";
        let findings = check(&[file("templates/service-templates.json", Some(patch))]);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].key, "generated-json:templates/service-templates.json");
        assert!(findings[0].body.contains("auto-generated"));
    }

    #[test]
    fn ignores_non_json_and_removed() {
        // Compose yaml is handled by the compose check, not here.
        assert!(check(&[file("templates/compose/x.yaml", Some("@@ -0,0 +1 @@\n+x"))]).is_empty());
        let removed = ChangedFile {
            filename: "templates/service-templates.json".into(),
            status: "removed".into(),
            patch: None,
        };
        assert!(check(&[removed]).is_empty());
    }
}
