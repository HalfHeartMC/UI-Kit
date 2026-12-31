use std::collections::HashMap;

use ui_arena::{Arena, Id};
use ui_atoms::{Atom, Atoms};

use crate::log::{Change, MutationLog, Reader};

pub type NodeId = Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    Html,
    Svg,
    MathMl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    Fragment,
    Doctype,
    Element(Namespace),
    Text,
    Comment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Standards,
    AlmostStandards,
    Quirks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub name: Atom,
    pub value: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Node {
    pub kind: Kind,
    pub name: Option<Atom>,
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub last_child: Option<NodeId>,
    pub previous: Option<NodeId>,
    pub next: Option<NodeId>,
}

pub struct Tree {
    pub(crate) nodes: Arena<Node>,
    atoms: Atoms,
    text: HashMap<NodeId, String>,
    attributes: HashMap<NodeId, Vec<Attribute>>,
    classes: HashMap<NodeId, Vec<Atom>>,
    contents: HashMap<NodeId, NodeId>,
    log: MutationLog,
    root: NodeId,
    pub mode: Mode,
}

fn blank(kind: Kind, name: Option<Atom>) -> Node {
    Node {
        kind,
        name,
        parent: None,
        first_child: None,
        last_child: None,
        previous: None,
        next: None,
    }
}

impl Default for Tree {
    fn default() -> Self {
        Tree::new()
    }
}

impl Tree {
    pub fn new() -> Tree {
        let mut nodes = Arena::default();
        let root = nodes.insert(blank(Kind::Document, None));
        Tree {
            nodes,
            atoms: Atoms::default(),
            text: HashMap::new(),
            attributes: HashMap::new(),
            classes: HashMap::new(),
            contents: HashMap::new(),
            log: MutationLog::default(),
            root,
            mode: Mode::default(),
        }
    }

    pub fn document(&self) -> NodeId {
        self.root
    }

    pub fn intern(&mut self, name: &str) -> Atom {
        self.atoms.intern(name)
    }

    pub fn atom_name(&self, atom: Atom) -> &str {
        self.atoms.name(atom).unwrap_or("")
    }

    pub fn register(&mut self) -> Reader {
        self.log.register()
    }

    pub fn drain(&mut self, reader: Reader) -> Vec<Change> {
        self.log.drain(reader)
    }

    pub fn create_element(&mut self, namespace: Namespace, name: &str) -> NodeId {
        let name = self.atoms.intern(name);
        self.nodes
            .insert(blank(Kind::Element(namespace), Some(name)))
    }

    fn create_with_text(&mut self, kind: Kind, text: &str) -> NodeId {
        let id = self.nodes.insert(blank(kind, None));
        self.text.insert(id, text.to_owned());
        id
    }

    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.create_with_text(Kind::Text, text)
    }

    pub fn create_comment(&mut self, text: &str) -> NodeId {
        self.create_with_text(Kind::Comment, text)
    }

    pub fn create_doctype(&mut self, name: &str) -> NodeId {
        self.create_with_text(Kind::Doctype, name)
    }

    pub fn template_contents(&mut self, template: NodeId) -> Option<NodeId> {
        self.nodes.get(template)?;
        let nodes = &mut self.nodes;
        Some(
            *self
                .contents
                .entry(template)
                .or_insert_with(|| nodes.insert(blank(Kind::Fragment, None))),
        )
    }

    pub fn contents(&self, template: NodeId) -> Option<NodeId> {
        self.contents.get(&template).copied()
    }

    pub fn kind(&self, id: NodeId) -> Option<Kind> {
        self.nodes.get(id).map(|node| node.kind)
    }

    pub fn name(&self, id: NodeId) -> Option<&str> {
        self.nodes
            .get(id)?
            .name
            .and_then(|atom| self.atoms.name(atom))
    }

    pub fn text(&self, id: NodeId) -> Option<&str> {
        self.text.get(&id).map(String::as_str)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.parent
    }

    pub fn first_child(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.first_child
    }

    pub fn last_child(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.last_child
    }

    pub fn previous_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.previous
    }

    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.next
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn contains(&self, ancestor: NodeId, mut node: NodeId) -> bool {
        loop {
            if node == ancestor {
                return true;
            }
            match self.parent(node) {
                Some(parent) => node = parent,
                None => return false,
            }
        }
    }

    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) -> bool {
        let valid = self.nodes.get(parent).is_some()
            && self.nodes.get(child).is_some()
            && !self.contains(child, parent)
            && before != Some(child)
            && before.is_none_or(|b| self.parent(b) == Some(parent));
        if !valid {
            return false;
        }
        self.detach(child);
        let previous = match before {
            Some(before) => self.previous_sibling(before),
            None => self.last_child(parent),
        };
        if let Some(node) = self.nodes.get_mut(child) {
            node.parent = Some(parent);
            node.previous = previous;
            node.next = before;
        }
        match previous.and_then(|id| self.nodes.get_mut(id)) {
            Some(node) => node.next = Some(child),
            None => {
                if let Some(node) = self.nodes.get_mut(parent) {
                    node.first_child = Some(child);
                }
            }
        }
        match before.and_then(|id| self.nodes.get_mut(id)) {
            Some(node) => node.previous = Some(child),
            None => {
                if let Some(node) = self.nodes.get_mut(parent) {
                    node.last_child = Some(child);
                }
            }
        }
        self.log.push(Change::ChildAdded { parent, child });
        true
    }

    pub fn append(&mut self, parent: NodeId, child: NodeId) -> bool {
        self.insert_before(parent, child, None)
    }

    pub fn detach(&mut self, child: NodeId) {
        let Some(node) = self.nodes.get(child).copied() else {
            return;
        };
        let Some(parent) = node.parent else {
            return;
        };
        match node.previous.and_then(|id| self.nodes.get_mut(id)) {
            Some(previous) => previous.next = node.next,
            None => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.first_child = node.next;
                }
            }
        }
        match node.next.and_then(|id| self.nodes.get_mut(id)) {
            Some(next) => next.previous = node.previous,
            None => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.last_child = node.previous;
                }
            }
        }
        if let Some(node) = self.nodes.get_mut(child) {
            node.parent = None;
            node.previous = None;
            node.next = None;
        }
        self.log.push(Change::ChildRemoved { parent, child });
    }

    pub fn remove(&mut self, id: NodeId) {
        if id == self.root {
            return;
        }
        self.detach(id);
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            let mut child = self.first_child(id);
            while let Some(current) = child {
                pending.push(current);
                child = self.next_sibling(current);
            }
            pending.extend(self.contents.remove(&id));
            self.nodes.remove(id);
            self.text.remove(&id);
            self.attributes.remove(&id);
            self.classes.remove(&id);
        }
    }

    pub fn set_text(&mut self, id: NodeId, value: &str) {
        if let Some(text) = self.text.get_mut(&id)
            && text != value
        {
            value.clone_into(text);
            self.log.push(Change::TextChanged { node: id });
        }
    }

    pub fn append_text(&mut self, id: NodeId, more: &str) {
        if let Some(text) = self.text.get_mut(&id)
            && !more.is_empty()
        {
            text.push_str(more);
            self.log.push(Change::TextChanged { node: id });
        }
    }

    pub fn attributes(&self, id: NodeId) -> &[Attribute] {
        self.attributes.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn attribute(&self, id: NodeId, name: &str) -> Option<&str> {
        self.attributes(id)
            .iter()
            .find(|a| self.atom_name(a.name) == name)
            .map(|a| a.value.as_str())
    }

    pub fn element_id(&self, id: NodeId) -> Option<&str> {
        self.attribute(id, "id")
    }

    pub fn data(&self, id: NodeId, key: &str) -> Option<&str> {
        self.attribute(id, &format!("data-{key}"))
    }

    pub fn classes(&self, id: NodeId) -> &[Atom] {
        self.classes.get(&id).map_or(&[], Vec::as_slice)
    }

    fn after_attribute_change(&mut self, id: NodeId, name: Atom) {
        if self.atom_name(name) != "class" {
            self.log.push(Change::AttributeChanged { node: id, name });
            return;
        }
        let value = self.attribute(id, "class").unwrap_or("").to_owned();
        let classes = value
            .split_ascii_whitespace()
            .map(|class| self.atoms.intern(class))
            .collect();
        self.classes.insert(id, classes);
        self.log.push(Change::ClassChanged { node: id });
    }

    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &str) {
        if !matches!(self.kind(id), Some(Kind::Element(_))) {
            return;
        }
        let name = self.atoms.intern(name);
        let list = self.attributes.entry(id).or_default();
        match list.iter_mut().find(|a| a.name == name) {
            Some(existing) if existing.value == value => return,
            Some(existing) => value.clone_into(&mut existing.value),
            None => list.push(Attribute {
                name,
                value: value.to_owned(),
            }),
        }
        self.after_attribute_change(id, name);
    }

    pub fn remove_attribute(&mut self, id: NodeId, name: &str) {
        let name = self.atoms.intern(name);
        let Some(list) = self.attributes.get_mut(&id) else {
            return;
        };
        let before = list.len();
        list.retain(|a| a.name != name);
        if list.len() != before {
            self.after_attribute_change(id, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(tree: &mut Tree) -> NodeId {
        tree.create_element(Namespace::Html, "div")
    }

    #[test]
    fn every_change_writes_exactly_one_record() {
        let mut tree = Tree::new();
        let (root, node) = (tree.document(), element(&mut tree));
        let text = tree.create_text("a");
        let reader = tree.register();
        let name = tree.intern("title");
        tree.append(root, node);
        assert_eq!(
            tree.drain(reader),
            [Change::ChildAdded {
                parent: root,
                child: node
            }]
        );
        tree.set_attribute(node, "title", "x");
        tree.set_attribute(node, "title", "x");
        assert_eq!(
            tree.drain(reader),
            [Change::AttributeChanged { node, name }]
        );
        tree.set_attribute(node, "class", "a b");
        assert_eq!(tree.classes(node).len(), 2);
        assert_eq!(tree.drain(reader), [Change::ClassChanged { node }]);
        tree.remove_attribute(node, "title");
        tree.remove_attribute(node, "title");
        assert_eq!(
            tree.drain(reader),
            [Change::AttributeChanged { node, name }]
        );
        tree.set_text(text, "b");
        assert_eq!(tree.drain(reader), [Change::TextChanged { node: text }]);
        tree.remove(node);
        assert_eq!(
            tree.drain(reader),
            [Change::ChildRemoved {
                parent: root,
                child: node
            }]
        );
    }

    #[test]
    fn readers_drain_independently() {
        let mut tree = Tree::new();
        let (first, second) = (tree.register(), tree.register());
        let (root, node) = (tree.document(), element(&mut tree));
        tree.append(root, node);
        assert_eq!(tree.drain(first).len(), 1);
        assert_eq!(tree.drain(first).len(), 0);
        assert_eq!(tree.drain(second).len(), 1);
        assert_eq!(tree.log.retained(), 0);
    }

    #[test]
    fn removed_subtrees_leave_no_working_ids() {
        let mut tree = Tree::new();
        let root = tree.document();
        let (outer, inner) = (element(&mut tree), element(&mut tree));
        tree.append(root, outer);
        tree.append(outer, inner);
        assert!(!tree.append(inner, outer));
        assert!(!tree.insert_before(outer, inner, Some(inner)));
        tree.remove(outer);
        let reused = element(&mut tree);
        assert_eq!(tree.kind(outer), None);
        assert_eq!(tree.kind(inner), None);
        assert_ne!(reused, inner);
        assert_eq!(tree.first_child(root), None);
    }
}
