use std::fs;
use std::path::{Path, PathBuf};

const MODULE_HEADINGS: [&str; 8] = [
    "Job",
    "Inputs and outputs",
    "Public pieces",
    "What it depends on",
    "Who uses it",
    "Rules it must keep",
    "How to test it",
    "Ideas not yet done",
];

const FEATURE_HEADINGS: [&str; 10] = [
    "What it is",
    "Why it exists",
    "How to use it",
    "What you will see",
    "How it works inside",
    "What is supported and what is not",
    "How it differs from Firefox",
    "Common mistakes",
    "Related features",
    "Tests that cover it",
];

pub fn missing_headings(page: &str, required: &[&str]) -> Vec<String> {
    required
        .iter()
        .filter(|heading| {
            !page
                .lines()
                .any(|line| line.trim_end() == format!("## {heading}"))
        })
        .map(|heading| (*heading).to_owned())
        .collect()
}

pub fn local_links(page: &str) -> Vec<&str> {
    page.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .filter_map(|target| target.split('#').next())
        .filter(|target| !target.is_empty() && !target.contains("://"))
        .collect()
}

fn pages(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(pages(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
    Ok(found)
}

pub fn check(root: &Path) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if !root.join(format!("docs/modules/{name}.md")).is_file() {
            found.push(format!("{name}: no module page"));
        }
    }
    for path in pages(&root.join("docs"))? {
        let page = fs::read_to_string(&path)?;
        let shown = path.display();
        let parent = path.parent().unwrap_or(root);
        let folder = parent.file_name().and_then(|name| name.to_str());
        let is_index = path.file_name().is_some_and(|name| name == "index.md");
        let required: &[&str] = match folder {
            Some("modules") if !is_index => &MODULE_HEADINGS,
            Some("features") if !is_index => &FEATURE_HEADINGS,
            _ => &[],
        };
        for heading in missing_headings(&page, required) {
            found.push(format!("{shown}: missing heading {heading}"));
        }
        for target in local_links(&page) {
            if !parent.join(target).exists() {
                found.push(format!("{shown}: broken link {target}"));
            }
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_missing_headings() {
        assert_eq!(
            missing_headings("## Job\n", &["Job", "Who uses it"]),
            ["Who uses it"]
        );
    }

    #[test]
    fn collects_only_local_links() {
        let page = "[a](b.md#c) [d](https://example.org) [e](#f)";
        assert_eq!(local_links(page), ["b.md"]);
    }
}
