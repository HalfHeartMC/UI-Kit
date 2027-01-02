use ui_tree::{Namespace, NodeId, Tree};

const SVG_LENGTHS: [&str; 6] = ["cx", "cy", "r", "x", "y", "width"];
const SVG_MORE_LENGTHS: [&str; 3] = ["rx", "ry", "height"];

fn number(tree: &Tree, id: NodeId, attribute: &str) -> Option<i64> {
    tree.attribute(id, attribute)?.trim().parse().ok()
}

fn direction(tree: &Tree, id: NodeId, name: &str, css: &mut String) {
    if name == "bdo" {
        css.push_str("unicode-bidi:isolate-override;");
    }
    let Some(value) = tree.attribute(id, "dir") else {
        return;
    };
    let value = value.to_ascii_lowercase();
    if matches!(value.as_str(), "ltr" | "rtl") {
        css.push_str(&format!("direction:{value};"));
    }
    if name != "bdo" && matches!(value.as_str(), "ltr" | "rtl" | "auto") {
        css.push_str("unicode-bidi:isolate;");
    }
}

fn replaced(tree: &Tree, id: NodeId, name: &str, css: &mut String) {
    let size = |attribute| number(tree, id, attribute).filter(|&n| n >= 0);
    let (width, height) = (size("width"), size("height"));
    if name != "canvas" {
        for (property, value) in [("width", width), ("height", height)] {
            if let Some(value) = value {
                css.push_str(&format!("{property}:{value}px;"));
            }
        }
    }
    if let (Some(width), Some(height)) = (width, height) {
        css.push_str(&format!("aspect-ratio:auto {width} / {height};"));
    }
}

fn svg(tree: &Tree, id: NodeId, css: &mut String) {
    for attribute in SVG_LENGTHS.iter().chain(&SVG_MORE_LENGTHS) {
        let value = tree.attribute(id, attribute);
        if let Some(value) = value.and_then(|v| v.trim().parse::<f32>().ok()) {
            css.push_str(&format!("{attribute}:{value}px;"));
        }
    }
    if let Some(path) = tree.attribute(id, "d")
        && !path.contains(['"', '\\'])
    {
        css.push_str(&format!("d:path(\"{path}\");"));
    }
}

pub(crate) fn css(tree: &Tree, id: NodeId, namespace: Namespace) -> String {
    let name = tree.name(id).unwrap_or("");
    let mut css = String::new();
    if namespace == Namespace::Svg {
        svg(tree, id, &mut css);
        return css;
    }
    if namespace != Namespace::Html {
        return css;
    }
    if tree
        .attribute(id, "hidden")
        .is_some_and(|value| !value.eq_ignore_ascii_case("until-found"))
    {
        css.push_str("display:none;");
    }
    direction(tree, id, name, &mut css);
    match name {
        "img" | "canvas" | "video" => replaced(tree, id, name, &mut css),
        "table" if tree.attribute(id, "border").is_some() => {
            let width = number(tree, id, "border").unwrap_or(1).max(0);
            css.push_str(&format!("border-width:{width}px;border-style:outset;"));
        }
        "ol" => {
            let start = number(tree, id, "start");
            if tree.attribute(id, "reversed").is_some() {
                let start = start.map_or_else(String::new, |s| format!(" {}", s + 1));
                css.push_str(&format!("counter-reset:reversed(list-item){start};"));
            } else if let Some(start) = start {
                css.push_str(&format!("counter-reset:list-item {};", start - 1));
            }
        }
        "td" | "th" => {
            let table = tree.ancestors(id).find(|&a| tree.name(a) == Some("table"));
            let bordered = table.is_some_and(|table| {
                tree.attribute(table, "border").is_some()
                    && number(tree, table, "border") != Some(0)
            });
            if bordered {
                css.push_str("border-width:1px;border-style:inset;");
            }
        }
        "li" => {
            if let Some(value) = number(tree, id, "value") {
                css.push_str(&format!("counter-set:list-item {value};"));
            }
        }
        _ => {}
    }
    css
}
