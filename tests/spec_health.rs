use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
struct Requirement {
    id: String,
    title: String,
    status: Option<String>,
    acceptance: bool,
    tests: Vec<String>,
    implementation: Vec<String>,
    file: String,
    line: usize,
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
}

fn requirement_files(specs: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(specs)
        .expect("read specs")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                return false;
            };
            path.extension().is_some_and(|ext| ext == "md")
                && name.len() > 3
                && name.as_bytes()[0].is_ascii_digit()
                && name.as_bytes()[1].is_ascii_digit()
                && name.as_bytes()[2] == b'-'
        })
        .collect();
    files.sort();
    files
}

fn backtick_values(line: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else {
            break;
        };
        values.push(after[..end].to_owned());
        rest = &after[end + 1..];
    }
    values
}

fn parse_requirements(specs: &Path) -> Vec<Requirement> {
    let mut requirements = Vec::new();
    for path in requirement_files(specs) {
        let text = fs::read_to_string(&path).expect("read spec file");
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("?")
            .to_owned();
        let mut current: Option<Requirement> = None;

        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if let Some(heading) = trimmed.strip_prefix("### ") {
                if let Some(requirement) = current.take() {
                    requirements.push(requirement);
                }
                let mut parts = heading.splitn(2, char::is_whitespace);
                let id = parts.next().unwrap_or_default();
                if id.starts_with("FR-") || id.starts_with("NFR-") {
                    let title = parts.next().unwrap_or_default().trim().to_owned();
                    current = Some(Requirement {
                        id: id.to_owned(),
                        title,
                        file: file.clone(),
                        line: index + 1,
                        ..Requirement::default()
                    });
                }
                continue;
            }

            let Some(requirement) = current.as_mut() else {
                continue;
            };

            if let Some(value) = trimmed.strip_prefix("- Status:") {
                requirement.status = Some(value.trim().to_owned());
            } else if trimmed.starts_with("- Acceptance:") {
                requirement.acceptance = true;
            } else if let Some(value) = trimmed.strip_prefix("- Tests:") {
                requirement.tests.extend(backtick_values(value));
            } else if let Some(value) = trimmed.strip_prefix("- Implementation:") {
                requirement.implementation.extend(backtick_values(value));
            }
        }

        if let Some(requirement) = current.take() {
            requirements.push(requirement);
        }
    }
    requirements
}

fn collect_rust_files(root: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|name| name.to_str()) == Some("target") {
                continue;
            }
            collect_rust_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

fn collect_test_names(root: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    collect_rust_files(root, &mut files);

    let mut names = BTreeSet::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if line.trim() != "#[test]" {
                continue;
            }
            let mut found = None;
            for next in lines.iter().skip(index + 1).take(4) {
                let trimmed = next.trim();
                if let Some(rest) = trimmed.strip_prefix("fn ") {
                    found = rest.split('(').next().map(str::trim);
                    break;
                }
            }
            if let Some(name) = found {
                names.insert(name.to_owned());
            }
        }
    }
    names
}

fn test_short_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

fn is_path_reference(value: &str) -> bool {
    value.contains('/')
        || value.ends_with(".rs")
        || value.ends_with(".ttf")
        || value.ends_with(".txt")
}

#[test]
fn specs_are_consistent_and_traceable() {
    let root = manifest_dir();
    let specs = root.join("specs");
    let requirements = parse_requirements(&specs);
    assert!(!requirements.is_empty(), "no requirements found in specs/");

    let test_names = collect_test_names(&root.join("src"))
        .into_iter()
        .chain(collect_test_names(&root.join("tests")))
        .collect::<BTreeSet<_>>();
    let mut referenced_tests = BTreeSet::new();
    let mut ids = BTreeMap::new();
    let mut counts = BTreeMap::<String, usize>::new();
    let mut errors = Vec::new();

    for requirement in &requirements {
        if ids
            .insert(requirement.id.clone(), requirement.line)
            .is_some()
        {
            errors.push(format!(
                "duplicate requirement id {} ({}:{} also defined earlier)",
                requirement.id, requirement.file, requirement.line
            ));
        }

        let status = requirement.status.as_deref().unwrap_or("");
        if !matches!(status, "implemented" | "manual" | "partial" | "planned") {
            errors.push(format!(
                "{}:{} {} has invalid/missing status {:?}",
                requirement.file, requirement.line, requirement.id, status
            ));
        }
        *counts.entry(status.to_owned()).or_default() += 1;

        if !requirement.acceptance {
            errors.push(format!(
                "{}:{} {} has no Acceptance line",
                requirement.file, requirement.line, requirement.id
            ));
        }

        if status == "implemented" && requirement.tests.is_empty() {
            errors.push(format!(
                "{}:{} {} ({}) is implemented but has no Tests",
                requirement.file, requirement.line, requirement.id, requirement.title
            ));
        }

        for test in &requirement.tests {
            let short = test_short_name(test);
            if !test_names.contains(short) {
                errors.push(format!(
                    "{}:{} {} references unknown test {}",
                    requirement.file, requirement.line, requirement.id, test
                ));
            }
            referenced_tests.insert(short.to_owned());
        }

        for path in &requirement.implementation {
            if is_path_reference(path) && !root.join(path).exists() {
                errors.push(format!(
                    "{}:{} {} references missing implementation path {}",
                    requirement.file, requirement.line, requirement.id, path
                ));
            }
        }
    }

    let unreferenced: Vec<_> = test_names.difference(&referenced_tests).cloned().collect();
    if !unreferenced.is_empty() {
        errors.push(format!(
            "tests not referenced by any requirement: {}",
            unreferenced.join(", ")
        ));
    }

    if !errors.is_empty() {
        panic!(
            "spec health check failed:\n\n{}\n\nRequirements: {} / Tests: {}",
            errors.join("\n"),
            requirements.len(),
            test_names.len()
        );
    }

    println!(
        "spec health OK: {} requirements, {} tests (implemented={}, manual={}, partial={}, planned={})",
        requirements.len(),
        test_names.len(),
        counts.get("implemented").copied().unwrap_or(0),
        counts.get("manual").copied().unwrap_or(0),
        counts.get("partial").copied().unwrap_or(0),
        counts.get("planned").copied().unwrap_or(0),
    );
}
