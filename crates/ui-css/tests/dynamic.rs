use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde_json::Value;
use ui_css::{Engine, HostData, Styled, Viewport};
use ui_markup::{Options, parse};
use ui_tree::{Namespace, NodeId, Tree};

mod common;

use common::{Files, needs_layout, paths, root};

type Styles = BTreeMap<String, BTreeMap<String, String>>;

struct Page {
    folder: PathBuf,
    golden: PathBuf,
    tree: Tree,
    engine: Engine,
}

impl Page {
    fn open(name: &str) -> Page {
        let folder = root().join("tests/corpus").join(name);
        let version = std::fs::read_dir(root().join("tests/golden"))
            .unwrap()
            .next();
        let golden = version.unwrap().unwrap().path().join(name);
        let text = std::fs::read_to_string(folder.join("index.html")).unwrap();
        let tree = parse(&text, &Options::default()).tree;
        let viewport = Viewport {
            width: 800.0,
            height: 600.0,
            ratio: 1.0,
        };
        let mut engine = Engine::new(viewport, tree.mode);
        let web_root = root().join("tests/wpt/files");
        let source = Files {
            folder: &folder,
            web_root: &web_root,
        };
        engine.add_document_sheets(&tree, &source);
        Page {
            folder,
            golden,
            tree,
            engine,
        }
    }

    fn steps(&self, file: &str) -> Vec<Value> {
        let text = std::fs::read_to_string(self.folder.join(file)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn elements(&self) -> Vec<(String, NodeId)> {
        let body = self
            .tree
            .descendants(self.tree.document())
            .find(|&id| self.tree.name(id) == Some("body"))
            .unwrap();
        let mut found = Vec::new();
        paths(&self.tree, body, "body".to_owned(), &mut found);
        found
    }

    fn find(&self, id: &str) -> NodeId {
        self.tree
            .descendants(self.tree.document())
            .find(|&node| self.tree.element_id(node) == Some(id))
            .unwrap_or_else(|| panic!("no element {id}"))
    }

    fn file(&self, step: usize, name: &str) -> String {
        let folder = match step {
            0 => self.golden.clone(),
            _ => self.golden.join(format!("step-{step}")),
        };
        std::fs::read_to_string(folder.join(name)).unwrap()
    }

    fn differences(&self, styled: &Styled, step: usize) -> Vec<String> {
        let mut expected: Styles = serde_json::from_str(&self.file(step, "styles.json")).unwrap();
        expected.remove("#state");
        let ours: HashMap<_, _> = styled.elements().collect();
        let mut found = Vec::new();
        let elements = self.elements();
        assert_eq!(elements.len(), expected.len(), "step {step}: element count");
        for (path, node) in elements {
            let computed = ours[&node].as_ref().unwrap();
            for (property, value) in &expected[&path] {
                let actual = computed.value(property);
                if !needs_layout(property) && actual.as_ref() != Some(value) {
                    found.push(format!(
                        "step {step} {path} {property}: {value:?} {actual:?}"
                    ));
                }
            }
        }
        found
    }

    fn apply(&mut self, operation: &Value) {
        let text = |index: usize| operation[index].as_str().unwrap_or("");
        let element = self.find(text(1));
        match text(0) {
            "set" => self.tree.set_attribute(element, text(2), text(3)),
            "remove" => self.tree.remove_attribute(element, text(2)),
            "delete" => self.tree.remove(element),
            "append" => {
                let child = self.tree.create_element(Namespace::Html, text(2));
                self.tree.set_attribute(child, "id", text(3));
                self.tree.append(element, child);
            }
            other => panic!("unknown operation {other}"),
        }
    }

    fn container_sizes(&self, step: usize, ids: &[&str]) -> HashMap<NodeId, (f32, f32)> {
        let boxes: HashMap<String, Vec<[i32; 4]>> =
            serde_json::from_str(&self.file(step, "boxes.json")).unwrap();
        let elements = self.elements();
        ids.iter()
            .map(|id| {
                let node = self.find(id);
                let (path, _) = elements.iter().find(|(_, n)| *n == node).unwrap();
                let [_, _, width, height] = boxes[path][0];
                (node, (width as f32 / 60.0, height as f32 / 60.0))
            })
            .collect()
    }
}

fn assert_clean(found: Vec<String>) {
    let mut seen = std::collections::BTreeMap::new();
    for line in &found {
        let key = line.splitn(3, ' ').nth(2).unwrap_or(line).to_owned();
        seen.entry(key).or_insert(line.clone());
    }
    let first: Vec<_> = seen.into_values().collect();
    assert!(found.is_empty(), "{} differences: {first:#?}", found.len());
}

fn follow_changes(name: &str, containers: &[&str]) {
    let mut page = Page::open(name);
    let mut host = HostData {
        containers: page.container_sizes(0, containers),
        ..HostData::default()
    };
    let mut styled = page.engine.style(&page.tree, &host);
    let mut found = page.differences(&styled, 0);
    for (index, step) in page.steps("changes.json").iter().enumerate() {
        for operation in step.as_array().unwrap() {
            page.apply(operation);
        }
        host.containers = page.container_sizes(index + 1, containers);
        page.engine.update(&mut styled, &page.tree, &host);
        found.extend(page.differences(&styled, index + 1));
    }
    assert_clean(found);
}

#[test]
fn has_selectors_match_firefox_after_each_change() {
    follow_changes("has", &[]);
}

#[test]
fn container_queries_match_firefox_after_each_resize() {
    follow_changes("containers", &["a", "b", "d", "inner", "e"]);
}

#[test]
fn imports_match_firefox() {
    let mut page = Page::open("imports");
    let styled = page.engine.style(&page.tree, &HostData::default());
    assert_clean(page.differences(&styled, 0));
}

#[test]
fn pointer_and_focus_states_match_firefox() {
    let mut page = Page::open("states");
    let (b, first, second, t, last) = (
        page.find("b"),
        page.find("first"),
        page.find("second"),
        page.find("t"),
        page.find("last"),
    );
    let none = None::<NodeId>;
    let steps = [
        (Some(b), none, none, false),
        (Some(b), Some(b), Some(b), false),
        (Some(b), none, Some(b), false),
        (Some(first), none, Some(b), false),
        (Some(second), none, Some(b), false),
        (Some(t), none, Some(b), false),
        (Some(t), Some(t), Some(t), true),
        (Some(t), none, Some(t), true),
        (Some(last), none, Some(t), true),
        (Some(last), none, Some(t), true),
    ];
    assert_eq!(page.steps("actions.json").len(), steps.len());
    let mut host = HostData::default();
    let mut styled = page.engine.style(&page.tree, &host);
    let mut found = page.differences(&styled, 0);
    for (index, (hover, active, focus, visible)) in steps.into_iter().enumerate() {
        host.hover = hover;
        host.active = active;
        host.focus = focus;
        host.focus_visible = visible;
        page.engine.update(&mut styled, &page.tree, &host);
        found.extend(page.differences(&styled, index + 1));
    }
    assert_clean(found);
}
