use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ui_asset_api::{AssetError, AssetSource};
use ui_css::{Computed, Engine, HostData, Shortcuts, Viewport};
use ui_markup::{Options, parse};
use ui_tree::{Kind, NodeId, Tree};

type Styles = BTreeMap<String, BTreeMap<String, String>>;

const NEEDS_LAYOUT: [&str; 8] = [
    "width",
    "height",
    "line-height",
    "transform",
    "transform-origin",
    "perspective-origin",
    "grid-template-columns",
    "grid-template-rows",
];

fn needs_layout(property: &str) -> bool {
    NEEDS_LAYOUT.contains(&property)
        || ["margin", "padding", "inset", "inline-size", "block-size"]
            .iter()
            .any(|prefix| property.starts_with(prefix))
        || matches!(property, "top" | "right" | "bottom" | "left")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn paths(tree: &Tree, node: NodeId, path: String, found: &mut Vec<(String, NodeId)>) {
    found.push((path.clone(), node));
    let elements = tree
        .children(node)
        .filter(|&c| matches!(tree.kind(c), Some(Kind::Element(_))))
        .filter(|&c| tree.name(c) != Some("script"));
    for (index, child) in elements.enumerate() {
        let name = tree.name(child).unwrap_or("");
        paths(tree, child, format!("{path}>{name}:{index}"), found);
    }
}

struct Files<'a> {
    folder: &'a Path,
    web_root: &'a Path,
}

impl AssetSource for Files<'_> {
    fn load(&self, name: &str) -> Result<Vec<u8>, AssetError> {
        let file = match name.strip_prefix('/') {
            Some(path) => self.web_root.join(path),
            None => self.folder.join(name),
        };
        std::fs::read(file).map_err(|_| AssetError::NotFound(name.to_owned()))
    }
}

fn computed_styles(page: &Path, web_root: &Path, share: bool) -> Vec<(String, Computed)> {
    let text = std::fs::read_to_string(page).unwrap_or_default();
    let parsed = parse(&text, &Options::default());
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        ratio: 1.0,
    };
    let mut engine = Engine::new(viewport, parsed.tree.mode);
    engine.shortcuts = Shortcuts {
        style_sharing: share,
        bloom_filter: share,
    };
    if let Ok(path) = page.strip_prefix(web_root) {
        engine.set_base(&format!("http://127.0.0.1:8765/{}", path.display()));
    }
    let source = Files {
        folder: page.parent().unwrap(),
        web_root,
    };
    engine.add_document_sheets(&parsed.tree, &source);
    let styled = engine.style(&parsed.tree, &HostData::default());
    let tree = &parsed.tree;
    let body = tree
        .descendants(tree.document())
        .find(|&id| tree.name(id) == Some("body"));
    let mut found = Vec::new();
    if let Some(body) = body {
        paths(tree, body, "body".to_owned(), &mut found);
    }
    let mut by_node: std::collections::HashMap<_, _> = styled.elements().collect();
    found
        .into_iter()
        .filter_map(|(path, id)| Some((path, by_node.remove(&id)??)))
        .collect()
}

fn pages() -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root().join("tests/corpus")).unwrap() {
        let folder = entry.unwrap().path();
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        found.push((name, folder.join("index.html")));
    }
    let manifest = std::fs::read_to_string(root().join("tests/wpt/manifest.txt")).unwrap();
    for page in manifest.lines().filter(|l| !l.is_empty()) {
        let name = format!("wpt/{}", page.trim_end_matches(".html"));
        found.push((name, root().join("tests/wpt/files").join(page)));
    }
    found.sort();
    found
}

#[test]
fn computed_styles_match_firefox_except_the_listed_properties() {
    let golden = root().join("tests/golden");
    let version = std::fs::read_dir(&golden)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let web_root = root().join("tests/wpt/files");
    let mut wrong: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let (mut compared, mut matched, mut missing) = (0, 0, BTreeSet::new());
    for (name, page) in pages() {
        let text = std::fs::read_to_string(version.join(&name).join("styles.json")).unwrap();
        let expected: Styles = serde_json::from_str(&text).unwrap();
        let ours: BTreeMap<_, _> = computed_styles(&page, &web_root, true)
            .into_iter()
            .collect();
        let unshared = computed_styles(&page, &web_root, false);
        let unshared: BTreeMap<_, _> = unshared.into_iter().collect();
        for (path, properties) in expected.iter().filter(|(path, _)| *path != "#state") {
            let Some(computed) = ours.get(path) else {
                missing.insert(format!("{name} {path}"));
                continue;
            };
            for (property, value) in properties {
                if needs_layout(property) {
                    continue;
                }
                let actual = computed.value(property);
                let alone = unshared.get(path);
                assert_eq!(
                    actual,
                    alone.and_then(|c| c.value(property)),
                    "{name} {path} {property} differs without the speed shortcuts"
                );
                compared += 1;
                if actual.as_ref() == Some(value) {
                    matched += 1;
                } else {
                    let entry = wrong
                        .entry(property.clone())
                        .or_insert_with(|| (0, format!("{name} {path}: {value:?} got {actual:?}")));
                    entry.0 += 1;
                }
            }
        }
    }
    let report: Vec<String> = wrong
        .iter()
        .map(|(property, (count, first))| format!("{property}\t{count}\t{first}"))
        .collect();
    if std::env::var_os("STYLE_REPORT").is_some() {
        std::fs::write("/tmp/style.tsv", report.join("\n")).unwrap();
        println!(
            "compared {compared} matched {matched} missing {:?}",
            missing
        );
    }
    let listed = std::fs::read_to_string(root().join("tests/style/known-mismatches.txt"))
        .unwrap_or_default();
    let listed: BTreeSet<&str> = listed.lines().collect();
    let failing: Vec<String> = wrong
        .iter()
        .map(|(property, (count, _))| format!("{property} {count}"))
        .collect();
    let failing: BTreeSet<&str> = failing.iter().map(String::as_str).collect();
    assert!(missing.is_empty(), "elements without style: {missing:?}");
    assert_eq!(failing, listed, "the known mismatches changed");
}
