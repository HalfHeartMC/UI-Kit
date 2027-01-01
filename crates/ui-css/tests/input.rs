use std::collections::BTreeMap;
use std::path::Path;

use ui_asset_api::{AssetError, AssetSource};
use ui_css::{Engine, HostData, Viewport};
use ui_markup::{Options, parse};

type Styles = BTreeMap<String, BTreeMap<String, String>>;

struct NoFiles;

impl AssetSource for NoFiles {
    fn load(&self, name: &str) -> Result<Vec<u8>, AssetError> {
        Err(AssetError::NotFound(name.to_owned()))
    }
}

#[test]
fn hover_press_and_focus_follow_the_recorded_firefox_steps() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = std::fs::read_to_string(root.join("tests/corpus/input/index.html")).unwrap();
    let version = std::fs::read_dir(root.join("tests/golden")).unwrap().next();
    let golden = version.unwrap().unwrap().path().join("input");
    let tree = parse(&page, &Options::default()).tree;
    let find = |name: &str| {
        tree.descendants(tree.document())
            .find(|&id| tree.name(id) == Some(name))
    };
    let (button, input) = (find("button"), find("input"));
    let steps = [
        (button, None, None, false),
        (button, button, button, false),
        (button, None, button, false),
        (input, None, input, true),
        (input, None, input, true),
    ];
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        ratio: 1.0,
    };
    let mut engine = Engine::new(viewport, tree.mode);
    engine.add_document_sheets(&tree, &NoFiles);
    let mut host = HostData::default();
    let mut styled = engine.style(&tree, &host);
    for (index, (hover, active, focus, visible)) in steps.into_iter().enumerate() {
        host.hover = hover;
        host.active = active;
        host.focus = focus;
        host.focus_visible = visible;
        engine.update(&mut styled, &tree, &host);
        let file = golden.join(format!("step-{}/styles.json", index + 1));
        let expected: Styles =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        for (path, node) in [("body>button:0", button), ("body>input:1", input)] {
            let computed = styled.computed(node.unwrap()).unwrap();
            for property in ["background-color", "color", "outline-style", "display"] {
                assert_eq!(
                    computed.value(property).as_ref(),
                    expected[path].get(property),
                    "step {} {path} {property}",
                    index + 1
                );
            }
        }
    }
}
