use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::Result;
use crate::capture::Session;
use crate::case;
use crate::golden;

pub fn references(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for marker in ["href=", "src=", "url(", "@import "] {
        for rest in text.split(marker).skip(1) {
            let rest = rest.trim_start();
            let value = match rest.chars().next() {
                Some(quote @ ('"' | '\'')) => rest[1..].split(quote).next(),
                _ => rest.split([' ', '>', ')', ';', '\n']).next(),
            };
            let value = value.unwrap_or("").split(['?', '#']).next().unwrap_or("");
            if !value.is_empty() && !value.contains(':') && !value.starts_with("//") {
                found.push(value.to_owned());
            }
        }
    }
    found
}

pub fn join(from: &str, reference: &str) -> Option<String> {
    let mut parts: Vec<&str> = match reference.strip_prefix('/') {
        Some(_) => Vec::new(),
        None => from.split('/').collect(),
    };
    parts.pop();
    for part in reference.split('/').filter(|part| !part.is_empty()) {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

pub fn is_reftest(text: &str) -> bool {
    ["rel=\"match\"", "rel='match'", "rel=match"]
        .iter()
        .any(|marker| text.contains(marker))
}

fn needed_files(checkout: &Path, page: &str) -> Result<BTreeSet<String>> {
    let mut seen = BTreeSet::new();
    let mut pending = vec![page.to_owned()];
    while let Some(path) = pending.pop() {
        let file = checkout.join(&path);
        if !file.is_file() || !seen.insert(path.clone()) {
            continue;
        }
        let kind = file.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(kind, "html" | "htm" | "css" | "svg") {
            continue;
        }
        let text = String::from_utf8_lossy(&fs::read(file)?).into_owned();
        let links = text.split("<link").skip(1).filter_map(|tag| {
            let tag = tag.split('>').next()?;
            (tag.contains("match") || tag.contains("help") || tag.contains("author"))
                .then(|| references(tag))
        });
        let ignored: BTreeSet<String> = links.flatten().collect();
        pending.extend(
            references(&text)
                .iter()
                .filter(|reference| !ignored.contains(*reference))
                .filter_map(|reference| join(&path, reference)),
        );
    }
    Ok(seen)
}

fn copy(from: &Path, to: &Path, files: &BTreeSet<String>) -> Result<()> {
    for path in files {
        let target = to.join(path);
        fs::create_dir_all(target.parent().ok_or("bad path")?)?;
        fs::copy(from.join(path), target)?;
    }
    Ok(())
}

fn html_files(checkout: &Path, folder: &str) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(checkout.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{folder}/{name}");
        if entry.file_type()?.is_dir() {
            if !matches!(name.as_str(), "reference" | "support") {
                found.extend(html_files(checkout, &path)?);
            }
        } else if name.ends_with(".html") && !name.ends_with("-ref.html") {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

pub struct Import<'a> {
    pub checkout: &'a Path,
    pub target: &'a Path,
    pub base: &'a str,
    pub session: &'a Session<'a>,
    pub manifest: Vec<String>,
    pub skipped: Vec<String>,
}

impl Import<'_> {
    fn freeze(&mut self, page: &str) -> Result<Option<String>> {
        let case = case::web_case(self.base, page);
        self.session.open(&case)?;
        let live = self.session.snapshot()?;
        let original = fs::read(self.target.join(page))?;
        fs::write(self.target.join(page), self.session.frozen_markup()?)?;
        self.session.open(&case)?;
        let differences = golden::compare(&live, &self.session.snapshot()?)?;
        if differences.is_empty() {
            return Ok(None);
        }
        fs::write(self.target.join(page), original)?;
        Ok(Some(format!(
            "frozen copy differs in {} places",
            differences.len()
        )))
    }

    pub fn area(&mut self, area: &str, plain: usize, scripted: usize) -> Result<()> {
        let (mut plain_left, mut scripted_left) = (plain, scripted);
        let mut eligible = 0;
        for page in html_files(self.checkout, area)? {
            let text = String::from_utf8_lossy(&fs::read(self.checkout.join(&page))?).into_owned();
            if !is_reftest(&text) {
                continue;
            }
            eligible += 1;
            let has_script = text.contains("<script");
            let left = if has_script {
                &mut scripted_left
            } else {
                &mut plain_left
            };
            if *left == 0 {
                continue;
            }
            *left -= 1;
            copy(
                self.checkout,
                self.target,
                &needed_files(self.checkout, &page)?,
            )?;
            let problem = if has_script {
                self.freeze(&page)
                    .unwrap_or_else(|error| Some(error.to_string()))
            } else {
                None
            };
            match problem {
                Some(reason) => {
                    fs::remove_file(self.target.join(&page))?;
                    let reason = reason.replace(['\n', '\t'], " ");
                    self.skipped.push(format!("{page}\t{reason}"));
                }
                None => self.manifest.push(page),
            }
        }
        println!("{area}: {eligible} reference tests found");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_local_references() {
        let text = "<link href=\"/fonts/ahem.css\"><img src=a.png><style>div { background: url('b/c.png') }</style><a href=\"http://x\">";
        assert_eq!(references(text), ["/fonts/ahem.css", "a.png", "b/c.png"]);
    }

    #[test]
    fn joins_paths_without_leaving_the_root() {
        assert_eq!(
            join("css/a/t.html", "../s.css").as_deref(),
            Some("css/s.css")
        );
        assert_eq!(
            join("css/a/t.html", "/fonts/f.ttf").as_deref(),
            Some("fonts/f.ttf")
        );
        assert_eq!(join("t.html", "../x"), None);
        assert!(is_reftest("<link rel=match href=a>") && !is_reftest("<p>"));
    }
}
