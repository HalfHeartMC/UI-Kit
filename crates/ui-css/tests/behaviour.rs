use ui_asset_api::{AssetError, AssetSource};
use ui_css::{Computed, Engine, HostData, Styled, Viewport};
use ui_markup::{Options, parse};
use ui_tree::{Mode, NodeId, Tree};

struct NoFiles;

impl AssetSource for NoFiles {
    fn load(&self, name: &str) -> Result<Vec<u8>, AssetError> {
        match name {
            "a.css" => Ok(b"@import 'b.css'; #t { text-indent: 1px }".to_vec()),
            "b.css" => Ok(b"#t { color: red }".to_vec()),
            "loop.css" => Ok(b"@import 'loop.css';".to_vec()),
            other => Err(AssetError::NotFound(other.to_owned())),
        }
    }
}

fn engine() -> Engine {
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        ratio: 1.0,
    };
    Engine::new(viewport, Mode::Standards)
}

fn find(tree: &Tree, id: &str) -> NodeId {
    tree.descendants(tree.document())
        .find(|&node| tree.element_id(node) == Some(id))
        .unwrap()
}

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
    engine.add_sheet("test", css, &NoFiles);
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

#[test]
fn imports_load_and_loops_stop() {
    let tree = parse(
        "<link rel=stylesheet href=a.css><div id=t>",
        &Options::default(),
    )
    .tree;
    let mut engine = engine();
    engine.add_document_sheets(&tree, &NoFiles);
    let styled = engine.style(&tree, &HostData::default());
    let computed = styled.computed(find(&tree, "t")).unwrap();
    assert_eq!(computed.value("color").unwrap(), RED);
    assert_eq!(computed.value("text-indent").unwrap(), "1px");
    assert!(engine.diagnostics.is_empty());
    engine.add_sheet("x", "@import 'loop.css'; @import 'none.css';", &NoFiles);
    assert_eq!(engine.diagnostics.len(), 2);
}

#[test]
fn only_affected_elements_are_restyled() {
    let html = "<div id=a></div><div id=b></div><div id=c></div>";
    let mut tree = parse(html, &Options::default()).tree;
    let mut engine = engine();
    let css = ".on { color: red } .on + div { color: red } #c:hover { color: red } \
               [data-v] { color: red }";
    engine.add_sheet("t", css, &NoFiles);
    let (a, b, c) = (find(&tree, "a"), find(&tree, "b"), find(&tree, "c"));
    let mut host = HostData::default();
    let mut styled = engine.style(&tree, &host);
    let red = |styled: &Styled, id| styled.computed(id).unwrap().value("color").unwrap() == RED;
    assert_eq!(engine.update(&mut styled, &tree, &host), 0);

    tree.set_attribute(a, "class", "on");
    assert_eq!(engine.update(&mut styled, &tree, &host), 2);
    assert!(red(&styled, a) && red(&styled, b) && !red(&styled, c));

    tree.remove_attribute(a, "class");
    assert_eq!(engine.update(&mut styled, &tree, &host), 2);
    assert!(!red(&styled, a) && !red(&styled, b));

    host.hover = Some(c);
    engine.update(&mut styled, &tree, &host);
    assert!(red(&styled, c));

    tree.set_attribute(b, "data-v", "1");
    engine.update(&mut styled, &tree, &host);
    assert!(red(&styled, b));

    tree.set_attribute(a, "style", "color: red");
    engine.update(&mut styled, &tree, &host);
    assert!(red(&styled, a));

    host.states.insert(a, vec!["x".to_owned()]);
    engine.add_sheet("s", "#a:state(x) + div { text-indent: 3px }", &NoFiles);
    engine.update(&mut styled, &tree, &host);
    let indent = styled.computed(b).unwrap().value("text-indent").unwrap();
    assert_eq!(indent, "3px");
}

#[test]
fn container_queries_use_the_size_from_the_host() {
    let tree = parse("<div id=box><p id=t></p></div>", &Options::default()).tree;
    let mut engine = engine();
    let css = "#box { container-type: inline-size } \
               @container (min-width: 200px) { #t { color: red } }";
    engine.add_sheet("t", css, &NoFiles);
    let mut host = HostData::default();
    let (boxed, target) = (find(&tree, "box"), find(&tree, "t"));
    host.containers.insert(boxed, (100.0, 100.0));
    let mut styled = engine.style(&tree, &host);
    let color = |styled: &Styled| styled.computed(target).unwrap().value("color").unwrap();
    assert_ne!(color(&styled), RED);
    host.containers.insert(boxed, (300.0, 100.0));
    engine.update(&mut styled, &tree, &host);
    assert_eq!(color(&styled), RED);
}

#[test]
fn changing_the_tree_keeps_unrelated_styles() {
    let html = "<section><div id=a></div></section><section><p id=b></p><p></p></section>\
                <section><div id=c></div></section>";
    let mut tree = parse(html, &Options::default()).tree;
    let mut engine = engine();
    engine.add_sheet(
        "t",
        "p + p { color: red } div:empty { text-indent: 1px }",
        &NoFiles,
    );
    let host = HostData::default();
    let mut styled = engine.style(&tree, &host);
    let total = styled.elements().count();
    let a = find(&tree, "a");
    let added = tree.create_element(ui_tree::Namespace::Html, "p");
    let second = tree.parent(find(&tree, "b")).unwrap();
    tree.append(second, added);
    let restyled = engine.update(&mut styled, &tree, &host);
    assert!(restyled > 0 && restyled < total, "{restyled} of {total}");
    let color = |styled: &Styled, id| styled.computed(id).unwrap().value("color").unwrap();
    assert_eq!(color(&styled, added), RED);

    let text = tree.create_text("x");
    tree.append(a, text);
    engine.update(&mut styled, &tree, &host);
    let indent = styled.computed(a).unwrap().value("text-indent").unwrap();
    assert_eq!(indent, "0px");

    tree.remove(added);
    engine.update(&mut styled, &tree, &host);
    assert!(styled.computed(added).is_none());
}

#[test]
fn has_selectors_follow_changes_without_restyling_everything() {
    let html = "<section><div id=a><i id=i></i></div></section><section><p></p><p></p></section>\
                <section><b id=s></b><u id=u></u></section>";
    let mut tree = parse(html, &Options::default()).tree;
    let mut engine = engine();
    let css = "#a:has(.on) { color: red } #a:has(b) { text-indent: 2px } \
               #s:has(+ .on) { color: red } section:has(> #a em) p { color: red }";
    engine.add_sheet("t", css, &NoFiles);
    let host = HostData::default();
    let mut styled = engine.style(&tree, &host);
    let total = styled.elements().count();
    let (a, i, s, u) = (
        find(&tree, "a"),
        find(&tree, "i"),
        find(&tree, "s"),
        find(&tree, "u"),
    );
    let value = |styled: &Styled, id, p| styled.computed(id).unwrap().value(p).unwrap();

    tree.set_attribute(i, "class", "on");
    let restyled = engine.update(&mut styled, &tree, &host);
    assert_eq!(value(&styled, a, "color"), RED, "descendant class");
    assert!(restyled < total, "{restyled} of {total}");

    tree.remove_attribute(i, "class");
    engine.update(&mut styled, &tree, &host);
    assert_ne!(value(&styled, a, "color"), RED, "class removed");

    let b = tree.create_element(ui_tree::Namespace::Html, "b");
    tree.append(i, b);
    let restyled = engine.update(&mut styled, &tree, &host);
    assert_eq!(value(&styled, a, "text-indent"), "2px", "descendant added");
    assert!(restyled < total, "{restyled} of {total}");

    tree.remove(b);
    engine.update(&mut styled, &tree, &host);
    assert_eq!(
        value(&styled, a, "text-indent"),
        "0px",
        "descendant removed"
    );

    tree.set_attribute(u, "class", "on");
    engine.update(&mut styled, &tree, &host);
    assert_eq!(value(&styled, s, "color"), RED, "next sibling class");
}

#[test]
fn lang_selectors_use_the_nearest_lang_attribute() {
    let plain = |_| HostData::default();
    let html = "<div lang=en-GB><p id=t></p></div>";
    assert_eq!(color(html, "p:lang(en) { color: red }", 800.0, plain), RED);
    assert_ne!(color(html, "p:lang(e) { color: red }", 800.0, plain), RED);
}
