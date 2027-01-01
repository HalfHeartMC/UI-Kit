use std::cell::Cell;
use std::collections::HashMap;

use selectors::matching::{ElementSelectorFlags, QuirksMode};
use style::data::ElementDataWrapper;
use style::properties::PropertyDeclarationBlock;
use style::properties::declaration_block::parse_style_attribute;
use style::servo_arc::Arc;
use style::shared_lock::{Locked, SharedRwLock};
use style::stylesheets::{CssRuleType, UrlExtraData};
use style::values::AtomIdent;
use style::{Atom, LocalName, Namespace};
use stylo_dom::ElementState;
use ui_tree::{Kind, Mode, NodeId, Tree};

pub struct ElementInfo {
    pub(crate) local: LocalName,
    pub(crate) namespace: Namespace,
    pub(crate) html: bool,
    pub(crate) id: Option<Atom>,
    pub(crate) classes: Vec<AtomIdent>,
    pub(crate) attributes: Vec<(LocalName, String)>,
    pub(crate) states: Vec<AtomIdent>,
    pub(crate) style: Option<Arc<Locked<PropertyDeclarationBlock>>>,
    pub(crate) state: ElementState,
}

pub struct Node {
    pub(crate) index: usize,
    pub(crate) owner: *const StyleDocument,
    pub(crate) source: NodeId,
    pub(crate) parent: Option<usize>,
    pub(crate) previous: Option<usize>,
    pub(crate) next: Option<usize>,
    pub(crate) children: Vec<usize>,
    pub(crate) element: Option<ElementInfo>,
    pub(crate) has_text: bool,
    pub(crate) data: ElementDataWrapper,
    pub(crate) has_data: Cell<bool>,
    pub(crate) dirty: Cell<bool>,
    pub(crate) flags: Cell<ElementSelectorFlags>,
}

unsafe impl Sync for Node {}
unsafe impl Send for Node {}

pub struct StyleDocument {
    pub(crate) nodes: Vec<Node>,
    pub(crate) lock: SharedRwLock,
    pub(crate) quirks: QuirksMode,
}

#[derive(Default)]
pub struct HostData {
    pub states: HashMap<NodeId, Vec<String>>,
    pub properties: HashMap<NodeId, Vec<(String, String)>>,
}

fn element_info(
    tree: &Tree,
    id: NodeId,
    namespace: ui_tree::Namespace,
    host: &HostData,
    lock: &SharedRwLock,
    url: &UrlExtraData,
    quirks: QuirksMode,
) -> ElementInfo {
    let name = tree.name(id).unwrap_or("");
    let namespace_url = match namespace {
        ui_tree::Namespace::Html => "http://www.w3.org/1999/xhtml",
        ui_tree::Namespace::Svg => "http://www.w3.org/2000/svg",
        ui_tree::Namespace::MathMl => "http://www.w3.org/1998/Math/MathML",
    };
    let attributes: Vec<(LocalName, String)> = tree
        .attributes(id)
        .iter()
        .map(|a| (LocalName::from(tree.atom_name(a.name)), a.value.clone()))
        .collect();
    let mut style_text = tree.attribute(id, "style").unwrap_or("").to_owned();
    for (property, value) in host.properties.get(&id).into_iter().flatten() {
        style_text.push_str(&format!(";{property}:{value}"));
    }
    let style = (!style_text.is_empty()).then(|| {
        let block = parse_style_attribute(&style_text, url, None, quirks, CssRuleType::Style);
        Arc::new(lock.wrap(block))
    });
    let has = |attribute: &str| tree.attribute(id, attribute).is_some();
    let mut state = ElementState::DEFINED;
    if matches!(name, "a" | "area") && has("href") {
        state |= ElementState::UNVISITED;
    }
    if matches!(
        name,
        "button" | "input" | "select" | "textarea" | "option" | "fieldset"
    ) {
        state |= if has("disabled") {
            ElementState::DISABLED
        } else {
            ElementState::ENABLED
        };
    }
    if (name == "input" && has("checked")) || (name == "option" && has("selected")) {
        state |= ElementState::CHECKED;
    }
    ElementInfo {
        local: LocalName::from(name),
        namespace: Namespace::from(namespace_url),
        html: namespace == ui_tree::Namespace::Html,
        id: tree.element_id(id).map(Atom::from),
        classes: tree
            .classes(id)
            .iter()
            .map(|&c| AtomIdent::from(tree.atom_name(c)))
            .collect(),
        attributes,
        states: host
            .states
            .get(&id)
            .into_iter()
            .flatten()
            .map(|s| AtomIdent::from(s.as_str()))
            .collect(),
        style,
        state,
    }
}

impl StyleDocument {
    pub fn new(
        tree: &Tree,
        host: &HostData,
        lock: SharedRwLock,
        url: &UrlExtraData,
    ) -> Box<StyleDocument> {
        let quirks = match tree.mode {
            Mode::Quirks => QuirksMode::Quirks,
            Mode::AlmostStandards => QuirksMode::LimitedQuirks,
            Mode::Standards => QuirksMode::NoQuirks,
        };
        let mut nodes: Vec<Node> = Vec::new();
        let mut pending = vec![(tree.document(), None::<usize>)];
        while let Some((source, parent)) = pending.pop() {
            let index = nodes.len();
            let element = match tree.kind(source) {
                Some(Kind::Element(namespace)) => Some(element_info(
                    tree, source, namespace, host, &lock, url, quirks,
                )),
                _ => None,
            };
            let previous = parent.and_then(|p| nodes[p].children.last().copied());
            if let Some(previous) = previous {
                nodes[previous].next = Some(index);
            }
            if let Some(parent) = parent {
                nodes[parent].children.push(index);
            }
            nodes.push(Node {
                index,
                owner: std::ptr::null(),
                source,
                parent,
                previous,
                next: None,
                children: Vec::new(),
                element,
                has_text: tree.text(source).is_some_and(|t| !t.is_empty())
                    && tree.kind(source) == Some(Kind::Text),
                data: ElementDataWrapper::default(),
                has_data: Cell::new(false),
                dirty: Cell::new(false),
                flags: Cell::new(ElementSelectorFlags::empty()),
            });
            let children: Vec<_> = tree.children(source).collect();
            pending.extend(children.into_iter().rev().map(|c| (c, Some(index))));
        }
        let mut document = Box::new(StyleDocument {
            nodes,
            lock,
            quirks,
        });
        let owner: *const StyleDocument = &*document;
        for node in &mut document.nodes {
            node.owner = owner;
        }
        document
    }

    pub fn quirks(&self) -> QuirksMode {
        self.quirks
    }

    pub fn lock(&self) -> &SharedRwLock {
        &self.lock
    }

    pub fn root_element(&self) -> Option<&Node> {
        self.nodes[0]
            .children
            .iter()
            .map(|&i| &self.nodes[i])
            .find(|n| n.element.is_some())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(|n| n.element.is_some())
    }
}
