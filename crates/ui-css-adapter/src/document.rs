use std::cell::Cell;
use std::collections::HashMap;

use selectors::matching::{ElementSelectorFlags, QuirksMode};
use style::attr::{AttrIdentifier, AttrValue};
use style::data::ElementDataWrapper;
use style::dom::OpaqueNode;
use style::invalidation::element::restyle_hints::RestyleHint;
use style::properties::PropertyDeclarationBlock;
use style::properties::declaration_block::parse_style_attribute;
use style::selector_parser::{Snapshot, SnapshotMap};
use style::servo::selector_parser::SnapshotFlags;
use style::servo_arc::Arc;
use style::shared_lock::{Locked, SharedRwLock};
use style::stylesheets::{CssRuleType, UrlExtraData};
use style::values::AtomIdent;
use style::{Atom, LocalName, Namespace};
use stylo_dom::ElementState;
use ui_tree::{Kind, Mode, NodeId, Tree};

#[derive(Clone)]
pub struct ElementInfo {
    pub(crate) style_text: String,
    pub(crate) container: Option<(f32, f32)>,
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
    pub(crate) has_snapshot: Cell<bool>,
    pub(crate) snapshot_handled: Cell<bool>,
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
    pub containers: HashMap<NodeId, (f32, f32)>,
    pub hover: Option<NodeId>,
    pub active: Option<NodeId>,
    pub focus: Option<NodeId>,
    pub focus_visible: bool,
}

fn within(tree: &Tree, target: Option<NodeId>, id: NodeId) -> bool {
    target.is_some_and(|t| t == id || tree.ancestors(t).any(|a| a == id))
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
    if within(tree, host.hover, id) {
        state |= ElementState::HOVER;
    }
    if within(tree, host.active, id) {
        state |= ElementState::ACTIVE;
    }
    if within(tree, host.focus, id) {
        state |= ElementState::FOCUS_WITHIN;
    }
    if host.focus == Some(id) {
        state |= ElementState::FOCUS;
        if host.focus_visible {
            state |= ElementState::FOCUSRING;
        }
    }
    ElementInfo {
        container: host.containers.get(&id).copied(),
        style_text,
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
                has_snapshot: Cell::new(false),
                snapshot_handled: Cell::new(false),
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

fn same(a: &ElementInfo, b: &ElementInfo) -> bool {
    a.attributes == b.attributes
        && a.states == b.states
        && a.state == b.state
        && a.style_text == b.style_text
        && a.container == b.container
}

fn snapshot(old: &ElementInfo, new: &ElementInfo) -> Snapshot {
    let mut snapshot = Snapshot::new();
    if old.state != new.state {
        snapshot.state = Some(old.state);
    }
    if old.attributes == new.attributes {
        return snapshot;
    }
    let names = old.attributes.iter().chain(&new.attributes).map(|(n, _)| n);
    for name in names {
        let value = |info: &ElementInfo| {
            info.attributes
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
        };
        if value(old) == value(new) || snapshot.changed_attrs.contains(name) {
            continue;
        }
        snapshot.changed_attrs.push(name.clone());
        snapshot.flags |= match &*name.0 {
            "class" => SnapshotFlags::CLASS_CHANGED,
            "id" => SnapshotFlags::ID_CHANGED,
            _ => SnapshotFlags::OTHER_ATTRIBUTES_CHANGED,
        };
    }
    let attrs = old.attributes.iter().map(|(name, value)| {
        let identifier = AttrIdentifier {
            local_name: name.clone(),
            name: name.clone(),
            namespace: Namespace::from(""),
            prefix: None,
        };
        let value = match &*name.0 {
            "class" => AttrValue::from_serialized_tokenlist(value.clone()),
            "id" => AttrValue::from_atomic(value.clone()),
            _ => AttrValue::String(value.clone()),
        };
        (identifier, value)
    });
    snapshot.attrs = Some(attrs.collect());
    snapshot
}

impl StyleDocument {
    fn same_shape(&self, other: &StyleDocument) -> bool {
        self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(a, b)| {
                a.source == b.source
                    && a.parent == b.parent
                    && a.has_text == b.has_text
                    && a.element.as_ref().map(|e| (&e.local, &e.namespace))
                        == b.element.as_ref().map(|e| (&e.local, &e.namespace))
            })
    }

    fn hint(&self, index: usize, hint: RestyleHint) {
        let node = &self.nodes[index];
        if node.has_data.get() {
            node.data.borrow_mut().hint.insert(hint);
        }
    }

    fn mark_ancestors(&self, index: usize) {
        let mut parent = self.nodes[index].parent;
        while let Some(index) = parent {
            self.nodes[index].dirty.set(true);
            parent = self.nodes[index].parent;
        }
    }

    pub fn apply(&mut self, mut new: Box<StyleDocument>) -> Option<SnapshotMap> {
        if !self.same_shape(&new) {
            return None;
        }
        let mut snapshots = SnapshotMap::new();
        for index in 0..self.nodes.len() {
            self.nodes[index].has_snapshot.set(false);
            self.nodes[index].snapshot_handled.set(false);
            let Some(info) = new.nodes[index].element.take() else {
                continue;
            };
            let Some(old) = self.nodes[index].element.replace(info.clone()) else {
                continue;
            };
            if same(&old, &info) {
                continue;
            }
            if old.states != info.states || old.container != info.container {
                let target = self.nodes[index].parent.filter(|&p| p != 0);
                self.hint(target.unwrap_or(index), RestyleHint::restyle_subtree());
                self.mark_ancestors(target.unwrap_or(index));
            }
            if old.style_text != info.style_text {
                self.hint(index, RestyleHint::RESTYLE_STYLE_ATTRIBUTE);
            }
            if old.state != info.state || old.attributes != info.attributes {
                self.nodes[index].has_snapshot.set(true);
                snapshots.insert(OpaqueNode(index + 1), snapshot(&old, &info));
            }
            self.mark_ancestors(index);
        }
        Some(snapshots)
    }
}
