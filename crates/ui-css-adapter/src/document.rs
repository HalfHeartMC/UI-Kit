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

use crate::hints;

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
    pub(crate) hints: Option<Arc<Locked<PropertyDeclarationBlock>>>,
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

fn presentational_hints(
    tree: &Tree,
    id: NodeId,
    namespace: ui_tree::Namespace,
    lock: &SharedRwLock,
    url: &UrlExtraData,
    quirks: QuirksMode,
) -> Option<Arc<Locked<PropertyDeclarationBlock>>> {
    let css = hints::css(tree, id, namespace);
    (!css.is_empty()).then(|| {
        let block = parse_style_attribute(&css, url, None, quirks, CssRuleType::Style);
        Arc::new(lock.wrap(block))
    })
}

fn disabled(tree: &Tree, id: NodeId) -> bool {
    if tree.attribute(id, "disabled").is_some() {
        return true;
    }
    let mut inside = id;
    tree.ancestors(id).any(|parent| {
        let legend = tree
            .children(parent)
            .find(|&child| tree.name(child) == Some("legend"));
        let disabling = match tree.name(parent) {
            Some("fieldset") => legend != Some(inside),
            Some("optgroup" | "select") => tree.name(id) == Some("option"),
            _ => false,
        };
        inside = parent;
        disabling && tree.attribute(parent, "disabled").is_some()
    })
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
        "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
    ) {
        state |= if disabled(tree, id) {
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
        hints: presentational_hints(tree, id, namespace, lock, url, quirks),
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
    fn hint_subtree(&self, index: usize) {
        let node = &self.nodes[index];
        if node.has_data.get() {
            node.data
                .borrow_mut()
                .hint
                .insert(RestyleHint::restyle_subtree());
        }
        self.mark_ancestors(index);
    }

    fn mark_ancestors(&self, index: usize) {
        let mut parent = self.nodes[index].parent;
        while let Some(index) = parent {
            self.nodes[index].dirty.set(true);
            parent = self.nodes[index].parent;
        }
    }

    fn parent_element_or_self(&self, index: usize) -> usize {
        self.nodes[index]
            .parent
            .filter(|&p| self.nodes[p].element.is_some())
            .unwrap_or(index)
    }

    fn is_empty_node(&self, index: usize) -> bool {
        let node = &self.nodes[index];
        !node
            .children
            .iter()
            .any(|&c| self.nodes[c].element.is_some() || self.nodes[c].has_text)
    }

    fn has_anchors_near(&self, changed: &[usize]) -> Vec<usize> {
        let anchor = ElementSelectorFlags::ANCHORS_RELATIVE_SELECTOR
            | ElementSelectorFlags::ANCHORS_RELATIVE_SELECTOR_NON_SUBJECT;
        let mut found = Vec::new();
        let mut seen = vec![false; self.nodes.len()];
        for &start in changed {
            let mut next = Some(start);
            while let Some(index) = next {
                let mut sibling = Some(index);
                while let Some(candidate) = sibling {
                    if std::mem::replace(&mut seen[candidate], true) {
                        break;
                    }
                    if self.nodes[candidate].flags.get().intersects(anchor) {
                        found.push(self.parent_element_or_self(candidate));
                    }
                    sibling = self.nodes[candidate].previous;
                }
                next = self.nodes[index].parent;
            }
        }
        found
    }

    fn child_sources(&self, index: usize) -> Vec<(NodeId, bool)> {
        self.nodes[index]
            .children
            .iter()
            .map(|&c| (self.nodes[c].source, self.nodes[c].has_text))
            .collect()
    }

    pub fn adopt(&mut self, old: &StyleDocument) -> SnapshotMap {
        let previous: HashMap<NodeId, usize> = old
            .nodes
            .iter()
            .map(|node| (node.source, node.index))
            .collect();
        let mut snapshots = SnapshotMap::new();
        let mut reshaped = Vec::new();
        let mut changed = Vec::new();
        let mut restyle = Vec::new();
        for index in 0..self.nodes.len() {
            let Some(&from) = previous.get(&self.nodes[index].source) else {
                continue;
            };
            let before = &old.nodes[from];
            if old.child_sources(from) != self.child_sources(index) {
                reshaped.push(index);
                changed.push(index);
                if old.is_empty_node(from) != self.is_empty_node(index) {
                    reshaped.push(self.parent_element_or_self(index));
                }
            }
            let (Some(was), Some(is)) = (&before.element, &self.nodes[index].element) else {
                continue;
            };
            if !before.has_data.get() {
                continue;
            }
            let state_changed = was.state != is.state || was.attributes != is.attributes;
            if was.states != is.states || was.container != is.container {
                restyle.push(self.parent_element_or_self(index));
            }
            let style_changed = was.style_text != is.style_text;
            if state_changed || was.states != is.states {
                changed.push(index);
            }
            if state_changed {
                snapshots.insert(OpaqueNode(index + 1), snapshot(was, is));
                self.nodes[index].has_snapshot.set(true);
                self.mark_ancestors(index);
            }
            let data = std::mem::take(&mut *before.data.borrow_mut());
            self.nodes[index].data = ElementDataWrapper::default();
            *self.nodes[index].data.borrow_mut() = data;
            self.nodes[index].has_data.set(true);
            self.nodes[index].flags.set(before.flags.get());
            if style_changed {
                let node = &self.nodes[index];
                node.data
                    .borrow_mut()
                    .hint
                    .insert(RestyleHint::RESTYLE_STYLE_ATTRIBUTE);
                self.mark_ancestors(index);
            }
        }
        restyle.extend(self.has_anchors_near(&changed));
        restyle.extend(
            reshaped
                .into_iter()
                .filter_map(|index| match self.nodes[index].element {
                    Some(_) => Some(index),
                    None => self.root_element().map(|root| root.index),
                }),
        );
        for index in restyle {
            self.hint_subtree(index);
        }
        snapshots
    }
}
