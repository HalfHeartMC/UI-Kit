use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use ui_markup::{Options, parse, parse_in};
use ui_tree::{Mode, Namespace, inner_html, serialize_document};

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/markup")
        .join(name);
    std::fs::read_to_string(path).unwrap_or_default()
}

fn ours(input: &str, context: &str) -> String {
    let options = Options::default();
    if context.is_empty() {
        let parsed = parse(input, &options);
        let mode = match parsed.tree.mode {
            Mode::Quirks => "quirks",
            Mode::Standards | Mode::AlmostStandards => "standards",
        };
        return format!("{mode}\n{}", serialize_document(&parsed.tree));
    }
    let raw = [
        "style",
        "script",
        "xmp",
        "iframe",
        "noembed",
        "noframes",
        "plaintext",
    ]
    .contains(&context);
    let context = match context.split_once(' ') {
        Some(("svg", name)) => (Namespace::Svg, name),
        Some((_, name)) => (Namespace::MathMl, name),
        None => (Namespace::Html, context),
    };
    let parsed = parse_in(input, context, &options);
    if raw {
        let children = parsed.tree.children(parsed.root);
        return children.filter_map(|id| parsed.tree.text(id)).collect();
    }
    inner_html(&parsed.tree, parsed.root)
}

#[test]
fn builds_the_same_tree_as_firefox() {
    let cases: Vec<BTreeMap<String, String>> = serde_json::from_str(&read("cases.json")).unwrap();
    let expected: BTreeMap<String, String> = serde_json::from_str(&read("firefox.json")).unwrap();
    let known: BTreeMap<String, Value> =
        serde_json::from_str(&read("known-differences.json")).unwrap_or_default();
    let mut wrong = Vec::new();
    for case in &cases {
        let name = &case["name"];
        let result = std::panic::catch_unwind(|| ours(&case["input"], &case["context"]));
        let same = result.is_ok_and(|result| Some(&result) == expected.get(name));
        if same == known.contains_key(name) {
            wrong.push(name.clone());
        }
    }
    if std::env::var_os("LIST_DIFFERENCES").is_some() {
        std::fs::write("/tmp/differences.txt", wrong.join("\n")).unwrap();
    }
    assert!(
        wrong.is_empty(),
        "{} of {} cases disagree with the known list, first: {:?}",
        wrong.len(),
        cases.len(),
        &wrong[..wrong.len().min(10)]
    );
}
