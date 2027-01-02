use std::path::{Path, PathBuf};

use ui_asset_api::{AssetError, AssetSource};
use ui_tree::{Kind, NodeId, Tree};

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

pub fn needs_layout(property: &str) -> bool {
    NEEDS_LAYOUT.contains(&property)
        || ["margin", "padding", "inset", "inline-size", "block-size"]
            .iter()
            .any(|prefix| property.starts_with(prefix))
        || matches!(property, "top" | "right" | "bottom" | "left")
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn paths(tree: &Tree, node: NodeId, path: String, found: &mut Vec<(String, NodeId)>) {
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

pub struct Files<'a> {
    pub folder: &'a Path,
    pub web_root: &'a Path,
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
