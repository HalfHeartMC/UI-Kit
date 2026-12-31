use std::fs;
use std::path::Path;

fn mentions(manifest: &str, name: &str) -> bool {
    let path = format!("../{name}\"");
    manifest.lines().any(|line| {
        let line = line.trim();
        let key = line.split(['=', '.']).next().unwrap_or("").trim();
        line.contains(&path) || key == name || line.ends_with(&format!("dependencies.{name}]"))
    })
}

pub fn violations(order: &[(String, bool)], name: &str, manifest: &str) -> Vec<String> {
    let Some(position) = order.iter().position(|(entry, _)| entry == name) else {
        return vec![format!("{name} is missing from the crate order file")];
    };
    let is_tool = order[position].1;
    order
        .iter()
        .enumerate()
        .filter(|(index, (other, _))| *index != position && mentions(manifest, other))
        .filter(|(index, (_, other_is_tool))| {
            if *other_is_tool {
                !is_tool
            } else {
                !is_tool && *index > position
            }
        })
        .map(|(_, (other, _))| format!("{name} must not depend on {other}"))
        .collect()
}

pub fn check(root: &Path) -> std::io::Result<Vec<String>> {
    let order: Vec<(String, bool)> = fs::read_to_string(root.join("reference/crate-order.txt"))?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| match line.strip_prefix("tool ") {
            Some(name) => (name.to_owned(), true),
            None => (line.to_owned(), false),
        })
        .collect();
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let manifest = fs::read_to_string(entry.path().join("Cargo.toml"))?;
        found.extend(violations(&order, &name, &manifest));
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order() -> Vec<(String, bool)> {
        vec![
            ("low".into(), false),
            ("high".into(), false),
            ("tool".into(), true),
        ]
    }

    #[test]
    fn rejects_upward_and_tool_dependencies() {
        let upward = "high = { path = \"../high\" }";
        assert_eq!(violations(&order(), "low", upward).len(), 1);
        assert_eq!(
            violations(&order(), "high", "[dev-dependencies.tool]").len(),
            1
        );
        assert_eq!(
            violations(&order(), "low", "high.workspace = true").len(),
            1
        );
        assert_eq!(
            violations(&order(), "low", "x = { path = \"../high\" }").len(),
            1
        );
    }

    #[test]
    fn allows_downward_dependencies() {
        let downward = "low = { path = \"../low\" }";
        assert!(violations(&order(), "high", downward).is_empty());
        assert!(violations(&order(), "tool", downward).is_empty());
    }
}
