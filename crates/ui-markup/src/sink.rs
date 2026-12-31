use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use html5ever::interface::{Attribute, ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{QualName, ns};
use ui_diag::{Diagnostic, Severity, Sink as _};
use ui_tree::{Kind, Mode, Namespace, NodeId, Tree};

use crate::{Limits, Options, Parsed};

pub struct Info {
    id: NodeId,
    name: Option<QualName>,
    html_inside: bool,
}

type Handle = Rc<Info>;

fn handle(id: NodeId, name: Option<QualName>) -> Handle {
    Rc::new(Info {
        id,
        name,
        html_inside: false,
    })
}

fn attribute_name(name: &QualName) -> Cow<'_, str> {
    let local: &str = &name.local;
    if name.ns == ns!(xlink) {
        format!("xlink:{local}").into()
    } else if name.ns == ns!(xml) {
        format!("xml:{local}").into()
    } else if name.ns == ns!(xmlns) && local != "xmlns" {
        format!("xmlns:{local}").into()
    } else {
        local.into()
    }
}

pub struct Sink {
    tree: RefCell<Tree>,
    diagnostics: RefCell<Vec<Diagnostic>>,
    limits: Limits,
    file: String,
    strict: bool,
    line: Cell<u64>,
    depth_reported: Cell<bool>,
    nodes_reported: Cell<bool>,
}

impl Sink {
    pub fn new(options: &Options) -> Sink {
        Sink {
            tree: RefCell::new(Tree::new()),
            diagnostics: RefCell::new(Vec::new()),
            limits: options.limits,
            file: options.file.clone(),
            strict: options.strict,
            line: Cell::new(1),
            depth_reported: Cell::new(false),
            nodes_reported: Cell::new(false),
        }
    }

    fn report(&self, severity: Severity, message: &str) {
        self.diagnostics.borrow_mut().report(Diagnostic {
            severity,
            file: self.file.clone(),
            line: u32::try_from(self.line.get()).unwrap_or(u32::MAX),
            message: message.to_owned(),
        });
    }

    pub fn limit(&self, message: &str) {
        self.report(Severity::Error, message);
    }

    fn once(&self, flag: &Cell<bool>, message: &str) {
        if !flag.replace(true) {
            self.limit(message);
        }
    }

    fn place(&self, parent: NodeId, before: Option<NodeId>, child: NodeOrText<Handle>) {
        let mut tree = self.tree.borrow_mut();
        let mut parent = parent;
        let mut before = before;
        let depth = tree.ancestors(parent).take(self.limits.depth).count();
        if depth >= self.limits.depth {
            self.once(
                &self.depth_reported,
                "nesting is too deep and was flattened",
            );
            if let Some(higher) = tree.parent(parent) {
                parent = higher;
                before = None;
            }
        }
        let full = tree.len() >= self.limits.nodes;
        match child {
            NodeOrText::AppendNode(node) => {
                if full && tree.parent(node.id).is_none() {
                    self.once(
                        &self.nodes_reported,
                        "too many nodes, the rest were dropped",
                    );
                } else {
                    tree.insert_before(parent, node.id, before);
                }
            }
            NodeOrText::AppendText(text) => {
                let script = tree.name(parent) == Some("script")
                    && matches!(
                        tree.kind(parent),
                        Some(Kind::Element(Namespace::Html | Namespace::Svg))
                    );
                if script {
                    return;
                }
                let previous = match before {
                    Some(before) => tree.previous_sibling(before),
                    None => tree.last_child(parent),
                };
                match previous.filter(|&p| tree.kind(p) == Some(Kind::Text)) {
                    Some(existing) => tree.append_text(existing, &text),
                    None if full => {
                        self.once(
                            &self.nodes_reported,
                            "too many nodes, the rest were dropped",
                        );
                    }
                    None => {
                        let node = tree.create_text(&text);
                        tree.insert_before(parent, node, before);
                    }
                }
            }
        }
    }

    fn set_attributes(&self, tree: &mut Tree, id: NodeId, attributes: Vec<Attribute>) {
        for attribute in attributes {
            let name = attribute_name(&attribute.name);
            if attribute.value.len() > self.limits.attribute_bytes {
                self.limit("an attribute value is too long and was dropped");
            } else if tree.attribute(id, &name).is_none() {
                tree.set_attribute(id, &name, &attribute.value);
            }
        }
    }
}

impl TreeSink for Sink {
    type Handle = Handle;
    type Output = Parsed;
    type ElemName<'a> = &'a QualName;

    fn finish(self) -> Parsed {
        let tree = self.tree.into_inner();
        Parsed {
            root: tree.document(),
            tree,
            diagnostics: self.diagnostics.into_inner(),
        }
    }

    fn parse_error(&self, message: Cow<'static, str>) {
        if self.strict {
            self.report(Severity::Warning, &message);
        }
    }

    fn set_current_line(&self, line: u64) {
        self.line.set(line);
    }

    fn get_document(&self) -> Handle {
        handle(self.tree.borrow().document(), None)
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> &'a QualName {
        target
            .name
            .as_ref()
            .expect("the parser asked for the name of a non-element")
    }

    fn create_element(
        &self,
        name: QualName,
        attributes: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Handle {
        let namespace = if name.ns == ns!(svg) {
            Namespace::Svg
        } else if name.ns == ns!(mathml) {
            Namespace::MathMl
        } else {
            Namespace::Html
        };
        let mut tree = self.tree.borrow_mut();
        let id = tree.create_element(namespace, &name.local);
        self.set_attributes(&mut tree, id, attributes);
        if flags.template {
            tree.template_contents(id);
        }
        Rc::new(Info {
            id,
            name: Some(name),
            html_inside: flags.mathml_annotation_xml_integration_point,
        })
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &Handle) -> bool {
        target.html_inside
    }

    fn create_comment(&self, text: StrTendril) -> Handle {
        handle(self.tree.borrow_mut().create_comment(&text), None)
    }

    fn create_pi(&self, _target: StrTendril, data: StrTendril) -> Handle {
        handle(self.tree.borrow_mut().create_comment(&data), None)
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        self.place(parent.id, None, child);
    }

    fn append_before_sibling(&self, sibling: &Handle, child: NodeOrText<Handle>) {
        let parent = self.tree.borrow().parent(sibling.id);
        if let Some(parent) = parent {
            self.place(parent, Some(sibling.id), child);
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        previous: &Handle,
        child: NodeOrText<Handle>,
    ) {
        if self.tree.borrow().parent(element.id).is_some() {
            self.append_before_sibling(element, child);
        } else {
            self.append(previous, child);
        }
    }

    fn append_doctype_to_document(&self, name: StrTendril, _: StrTendril, _: StrTendril) {
        let mut tree = self.tree.borrow_mut();
        let doctype = tree.create_doctype(&name);
        let document = tree.document();
        tree.append(document, doctype);
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        let contents = self.tree.borrow_mut().template_contents(target.id);
        handle(contents.unwrap_or(target.id), None)
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        x.id == y.id
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.tree.borrow_mut().mode = match mode {
            QuirksMode::Quirks => Mode::Quirks,
            QuirksMode::LimitedQuirks => Mode::AlmostStandards,
            QuirksMode::NoQuirks => Mode::Standards,
        };
    }

    fn add_attrs_if_missing(&self, target: &Handle, attributes: Vec<Attribute>) {
        self.set_attributes(&mut self.tree.borrow_mut(), target.id, attributes);
    }

    fn remove_from_parent(&self, target: &Handle) {
        self.tree.borrow_mut().detach(target.id);
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let mut tree = self.tree.borrow_mut();
        while let Some(child) = tree.first_child(node.id) {
            if !tree.append(new_parent.id, child) {
                break;
            }
        }
    }
}
