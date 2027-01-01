use ui_css::{Computed, Engine, HostData, Styled, Viewport};
use ui_markup::{Options, parse};
use ui_tree::{Mode, NodeId, Tree};

fn style(html: &str, css: &str, width: f32, host: impl FnOnce(NodeId) -> HostData) -> Computed {
    let tree: Tree = parse(html, &Options::default()).tree;
    let target = tree
        .descendants(tree.document())
        .find(|&id| tree.element_id(id) == Some("t"))
        .unwrap();
    let viewport = Viewport {
        width,
        height: 600.0,
        ratio: 1.0,
    };
    let mut engine = Engine::new(viewport, Mode::Standards);
    engine.add_sheet("test", css);
    let styled: Styled = engine.style(&tree, &host(target));
    styled.computed(target).unwrap()
}

fn color(html: &str, css: &str, width: f32, host: impl FnOnce(NodeId) -> HostData) -> String {
    style(html, css, width, host).value("color").unwrap()
}

const RED: &str = "rgb(255, 0, 0)";

#[test]
fn cascade_specificity_and_inline_style() {
    let css = "#t { color: blue } div { color: red }";
    let plain = |_| HostData::default();
    assert_eq!(color("<div id=t>", css, 800.0, plain), "rgb(0, 0, 255)");
    assert_eq!(
        color("<div id=t style='color:red'>", css, 800.0, plain),
        RED
    );
}

#[test]
fn custom_properties_calc_and_media_queries() {
    let css = ":root { --c: red } @media (max-width: 500px) { #t { color: var(--c) } } \
               #t { text-indent: calc(2px * 3) }";
    let plain = |_| HostData::default();
    assert_eq!(color("<div id=t>", css, 400.0, plain), RED);
    let wide = style("<div id=t>", css, 800.0, plain);
    assert_ne!(wide.value("color").unwrap(), RED);
    assert_eq!(wide.value("text-indent").unwrap(), "6px");
}

#[test]
fn host_states_and_host_properties() {
    let css = "#t:state(low-health) { color: red }";
    let with_state = |id| {
        let mut host = HostData::default();
        host.states.insert(id, vec!["low-health".to_owned()]);
        host
    };
    assert_eq!(color("<div id=t>", css, 800.0, with_state), RED);
    assert_ne!(
        color("<div id=t>", css, 800.0, |_| HostData::default()),
        RED
    );

    let with_property = |id| {
        let mut host = HostData::default();
        host.properties
            .insert(id, vec![("--hp".to_owned(), "red".to_owned())]);
        host
    };
    let css = "#t { color: var(--hp, blue) }";
    assert_eq!(color("<div id=t>", css, 800.0, with_property), RED);
}

#[test]
fn has_and_structural_selectors() {
    let css = "div:has(> b) { color: red }";
    let plain = |_| HostData::default();
    assert_eq!(color("<div id=t><b></b></div>", css, 800.0, plain), RED);
    assert_ne!(color("<div id=t><i></i></div>", css, 800.0, plain), RED);
}
