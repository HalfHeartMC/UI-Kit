use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::Result;

#[derive(Debug, PartialEq)]
pub struct Case {
    pub name: String,
    pub url: String,
    pub width: u64,
    pub height: u64,
    pub ratio: f64,
    pub steps: Vec<Value>,
    pub changes: Vec<Value>,
}

pub fn parse(name: String, url: String, settings: &str, steps: &str) -> Result<Case> {
    let settings: Value = serde_json::from_str(settings)?;
    let number = |key: &str| {
        settings[key]
            .as_u64()
            .filter(|&value| value > 0)
            .ok_or_else(|| format!("{name}: {key} must be a positive whole number"))
    };
    let (width, height) = (number("width")?, number("height")?);
    let ratio = settings["ratio"].as_f64().unwrap_or(1.0);
    let steps = serde_json::from_str(steps)?;
    Ok(Case {
        name,
        url,
        width,
        height,
        ratio,
        steps,
        changes: Vec::new(),
    })
}

pub fn web_case(base: &str, path: &str) -> Case {
    Case {
        name: format!("wpt/{}", path.trim_end_matches(".html")),
        url: format!("{base}/{path}"),
        width: 800,
        height: 600,
        ratio: 1.0,
        steps: Vec::new(),
        changes: Vec::new(),
    }
}

pub fn load_all(corpus: &Path) -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    for entry in fs::read_dir(corpus)? {
        let folder = entry?.path().canonicalize()?;
        let name = folder
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("bad test folder name")?
            .to_owned();
        let settings = fs::read_to_string(folder.join("test.json"))?;
        let actions = folder.join("actions.json");
        let steps = if actions.exists() {
            fs::read_to_string(actions)?
        } else {
            "[]".to_owned()
        };
        let url = format!("file://{}", folder.join("index.html").display());
        let mut case = parse(name, url, &settings, &steps)?;
        let changes = folder.join("changes.json");
        if changes.exists() {
            case.changes = serde_json::from_str(&fs::read_to_string(changes)?)?;
        }
        cases.push(case);
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_viewport_and_reads_steps() {
        let load = |settings| parse("a".into(), "u".into(), settings, "[[]]");
        let case = load("{\"width\": 8, \"height\": 9}").unwrap();
        assert_eq!((case.width, case.ratio, case.steps.len()), (8, 1.0, 1));
        assert!(load("{\"width\": 0, \"height\": 9}").is_err());
    }
}
