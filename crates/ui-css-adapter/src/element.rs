use std::hash::{Hash, Hasher};
use std::ptr::NonNull;

use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::{BLOOM_HASH_MASK, BloomFilter};
use selectors::matching::{ElementSelectorFlags, MatchingContext, QuirksMode};
use selectors::{Element, OpaqueElement};
use style::applicable_declarations::ApplicableDeclarationBlock;
use style::bloom::each_relevant_element_hash;
use style::context::SharedStyleContext;
use style::data::{ElementDataMut, ElementDataRef};
use style::dom::{LayoutIterator, NodeInfo, OpaqueNode, TDocument, TElement, TNode, TShadowRoot};
use style::properties::{ComputedValues, PropertyDeclarationBlock};
use style::rule_tree::{CascadeLevel, CascadeOrigin, StyleSourceBorrow};
use style::selector_parser::{NonTSPseudoClass, PseudoElement, RestyleDamage, SelectorImpl};
use style::servo_arc::{Arc, ArcBorrow};
use style::shared_lock::{Locked, SharedRwLock};
use style::stylesheets::layer_rule::LayerOrder;
use style::stylesheets::scope_rule::ImplicitScopeRoot;
use style::values::{AtomIdent, AtomString};
use style::{CaseSensitivityExt, LocalName, Namespace};
use stylo_dom::ElementState;
use ui_tree::NodeId;

use crate::document::{ElementInfo, Node, StyleDocument};

impl Node {
    fn document(&self) -> &StyleDocument {
        unsafe { &*self.owner }
    }

    fn at(&self, index: Option<usize>) -> Option<&Node> {
        index.map(|i| &self.document().nodes[i])
    }

    fn info(&self) -> &ElementInfo {
        self.element.as_ref().expect("not an element")
    }

    pub fn source(&self) -> NodeId {
        self.source
    }

    pub fn style(&self) -> Option<Arc<ComputedValues>> {
        self.has_data
            .get()
            .then(|| self.data.borrow().styles.get_primary().cloned())
            .flatten()
    }

    pub fn parent_style(&self) -> Option<Arc<ComputedValues>> {
        self.at(self.parent)?.style()
    }

    fn children_iter(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().map(|&i| &self.document().nodes[i])
    }
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.element {
            Some(e) => write!(f, "<{}> #{}", *e.local, self.index),
            None => write!(f, "node #{}", self.index),
        }
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Node) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Node {}

impl Hash for Node {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<'a> TDocument for &'a Node {
    type ConcreteNode = &'a Node;

    fn as_node(&self) -> &'a Node {
        self
    }

    fn is_html_document(&self) -> bool {
        true
    }

    fn quirks_mode(&self) -> QuirksMode {
        self.document().quirks
    }

    fn shared_lock(&self) -> &SharedRwLock {
        &self.document().lock
    }
}

impl NodeInfo for &Node {
    fn is_element(&self) -> bool {
        self.element.is_some()
    }

    fn is_text_node(&self) -> bool {
        self.element.is_none() && self.has_text
    }
}

impl<'a> TShadowRoot for &'a Node {
    type ConcreteNode = &'a Node;

    fn as_node(&self) -> &'a Node {
        self
    }

    fn host(&self) -> &'a Node {
        unreachable!("there are no shadow roots")
    }

    fn style_data<'b>(&self) -> Option<&'b style::stylist::CascadeData>
    where
        Self: 'b,
    {
        None
    }
}

impl<'a> TNode for &'a Node {
    type ConcreteElement = &'a Node;
    type ConcreteDocument = &'a Node;
    type ConcreteShadowRoot = &'a Node;

    fn parent_node(&self) -> Option<Self> {
        let node: &'a Node = self;
        node.at(node.parent)
    }

    fn first_child(&self) -> Option<Self> {
        let node: &'a Node = self;
        node.at(node.children.first().copied())
    }

    fn last_child(&self) -> Option<Self> {
        let node: &'a Node = self;
        node.at(node.children.last().copied())
    }

    fn prev_sibling(&self) -> Option<Self> {
        let node: &'a Node = self;
        node.at(node.previous)
    }

    fn next_sibling(&self) -> Option<Self> {
        let node: &'a Node = self;
        node.at(node.next)
    }

    fn owner_doc(&self) -> Self {
        let node: &'a Node = self;
        &node.document().nodes[0]
    }

    fn is_in_document(&self) -> bool {
        true
    }

    fn traversal_parent(&self) -> Option<Self> {
        self.parent_node().filter(|p| p.element.is_some())
    }

    fn opaque(&self) -> OpaqueNode {
        OpaqueNode(self.index + 1)
    }

    fn debug_id(self) -> usize {
        self.index
    }

    fn as_element(&self) -> Option<Self> {
        self.element.is_some().then_some(*self)
    }

    fn as_document(&self) -> Option<Self> {
        (self.index == 0).then_some(*self)
    }

    fn as_shadow_root(&self) -> Option<Self> {
        None
    }
}

impl Element for &Node {
    type Impl = SelectorImpl;

    fn opaque(&self) -> OpaqueElement {
        let pointer = NonNull::new((self.index + 1) as *mut ()).expect("index plus one");
        OpaqueElement::from_ptr(pointer)
    }

    fn parent_element(&self) -> Option<Self> {
        TElement::traversal_parent(self)
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        std::iter::successors(TNode::prev_sibling(self), TNode::prev_sibling)
            .find(|n| n.element.is_some())
    }

    fn next_sibling_element(&self) -> Option<Self> {
        std::iter::successors(TNode::next_sibling(self), TNode::next_sibling)
            .find(|n| n.element.is_some())
    }

    fn first_element_child(&self) -> Option<Self> {
        let node: &Node = self;
        node.children_iter().find(|n| n.element.is_some())
    }

    fn is_html_element_in_html_document(&self) -> bool {
        self.info().html
    }

    fn has_local_name(&self, local_name: &web_atoms::LocalName) -> bool {
        &*self.info().local.0 == local_name
    }

    fn has_namespace(&self, namespace: &web_atoms::Namespace) -> bool {
        &*self.info().namespace.0 == namespace
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.info().local == other.info().local && self.info().namespace == other.info().namespace
    }

    fn attr_matches(
        &self,
        namespace: &NamespaceConstraint<&Namespace>,
        local_name: &LocalName,
        operation: &AttrSelectorOperation<&AtomString>,
    ) -> bool {
        let any_or_empty = match namespace {
            NamespaceConstraint::Any => true,
            NamespaceConstraint::Specific(namespace) => namespace.0.is_empty(),
        };
        any_or_empty
            && self
                .info()
                .attributes
                .iter()
                .any(|(name, value)| name == local_name && operation.eval_str(value))
    }

    fn match_non_ts_pseudo_class(
        &self,
        pseudo_class: &NonTSPseudoClass,
        _context: &mut MatchingContext<SelectorImpl>,
    ) -> bool {
        if let NonTSPseudoClass::CustomState(name) = pseudo_class {
            return self.has_custom_state(&name.0);
        }
        if let NonTSPseudoClass::Lang(lang) = pseudo_class {
            return self.match_element_lang(None, lang);
        }
        let flag = pseudo_class.state_flag();
        !flag.is_empty() && self.info().state.intersects(flag)
    }

    fn match_pseudo_element(
        &self,
        _pseudo: &PseudoElement,
        _context: &mut MatchingContext<SelectorImpl>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, flags: ElementSelectorFlags) {
        let own = flags.for_self();
        self.flags.set(self.flags.get() | own);
        let parent = flags.for_parent();
        if let Some(node) = TNode::parent_node(self) {
            node.flags.set(node.flags.get() | parent);
        }
    }

    fn is_link(&self) -> bool {
        self.info()
            .state
            .intersects(ElementState::VISITED_OR_UNVISITED)
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &AtomIdent, case: CaseSensitivity) -> bool {
        self.info()
            .id
            .as_ref()
            .is_some_and(|own| case.eq_atom(own, &id.0))
    }

    fn has_class(&self, name: &AtomIdent, case: CaseSensitivity) -> bool {
        self.info()
            .classes
            .iter()
            .any(|own| case.eq_atom(&own.0, &name.0))
    }

    fn has_custom_state(&self, name: &AtomIdent) -> bool {
        self.info().states.contains(name)
    }

    fn imported_part(&self, _name: &AtomIdent) -> Option<AtomIdent> {
        None
    }

    fn is_part(&self, _name: &AtomIdent) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        let node: &Node = self;
        !node
            .children_iter()
            .any(|child| child.element.is_some() || child.has_text)
    }

    fn is_root(&self) -> bool {
        TNode::parent_node(self).is_some_and(|p| p.index == 0)
    }

    fn add_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        each_relevant_element_hash(*self, |hash| filter.insert_hash(hash & BLOOM_HASH_MASK));
        true
    }
}

pub struct Children<'a> {
    parent: &'a Node,
    index: usize,
}

impl<'a> Iterator for Children<'a> {
    type Item = &'a Node;
    fn next(&mut self) -> Option<&'a Node> {
        let &child = self.parent.children.get(self.index)?;
        self.index += 1;
        self.parent.at(Some(child))
    }
}

impl<'a> TElement for &'a Node {
    type ConcreteNode = &'a Node;
    type TraversalChildrenIterator = Children<'a>;

    fn as_node(&self) -> &'a Node {
        self
    }

    fn traversal_children(&self) -> LayoutIterator<Children<'a>> {
        LayoutIterator(Children {
            parent: self,
            index: 0,
        })
    }

    fn is_html_element(&self) -> bool {
        self.info().html
    }

    fn is_mathml_element(&self) -> bool {
        self.info().namespace.0.ends_with("MathML")
    }

    fn is_svg_element(&self) -> bool {
        self.info().namespace.0.ends_with("svg")
    }

    fn style_attribute(&self) -> Option<ArcBorrow<'_, Locked<PropertyDeclarationBlock>>> {
        self.info().style.as_ref().map(|s| s.borrow_arc())
    }

    fn animation_rule(
        &self,
        _context: &SharedStyleContext,
    ) -> Option<Arc<Locked<PropertyDeclarationBlock>>> {
        None
    }

    fn transition_rule(
        &self,
        _context: &SharedStyleContext,
    ) -> Option<Arc<Locked<PropertyDeclarationBlock>>> {
        None
    }

    fn state(&self) -> ElementState {
        self.info().state
    }

    fn has_part_attr(&self) -> bool {
        false
    }

    fn exports_any_part(&self) -> bool {
        false
    }

    fn id(&self) -> Option<&style::Atom> {
        self.element.as_ref()?.id.as_ref()
    }

    fn each_class<F>(&self, mut callback: F)
    where
        F: FnMut(&AtomIdent),
    {
        self.info().classes.iter().for_each(&mut callback);
    }

    fn each_custom_state<F>(&self, mut callback: F)
    where
        F: FnMut(&AtomIdent),
    {
        self.info().states.iter().for_each(&mut callback);
    }

    fn each_attr_name<F>(&self, mut callback: F)
    where
        F: FnMut(&LocalName),
    {
        self.info().attributes.iter().for_each(|(n, _)| callback(n));
    }

    fn has_dirty_descendants(&self) -> bool {
        self.dirty.get()
    }

    fn has_snapshot(&self) -> bool {
        self.has_snapshot.get()
    }

    fn handled_snapshot(&self) -> bool {
        self.snapshot_handled.get()
    }

    unsafe fn set_handled_snapshot(&self) {
        self.snapshot_handled.set(true);
    }

    unsafe fn set_dirty_descendants(&self) {
        self.dirty.set(true);
    }

    unsafe fn unset_dirty_descendants(&self) {
        self.dirty.set(false);
    }

    fn store_children_to_process(&self, _n: isize) {
        unreachable!("the traversal is sequential")
    }

    fn did_process_child(&self) -> isize {
        unreachable!("the traversal is sequential")
    }

    unsafe fn ensure_data(&self) -> ElementDataMut<'_> {
        self.has_data.set(true);
        self.data.borrow_mut()
    }

    unsafe fn clear_data(&self) {
        *self.data.borrow_mut() = Default::default();
        self.has_data.set(false);
    }

    fn has_data(&self) -> bool {
        self.has_data.get()
    }

    fn borrow_data(&self) -> Option<ElementDataRef<'_>> {
        self.has_data.get().then(|| self.data.borrow())
    }

    fn mutate_data(&self) -> Option<ElementDataMut<'_>> {
        self.has_data.get().then(|| self.data.borrow_mut())
    }

    fn skip_item_display_fixup(&self) -> bool {
        false
    }

    fn may_have_animations(&self) -> bool {
        false
    }

    fn set_may_have_animations(&self) {}

    fn has_animations(&self, _context: &SharedStyleContext) -> bool {
        false
    }

    fn has_css_animations(
        &self,
        _context: &SharedStyleContext,
        _pseudo: Option<PseudoElement>,
    ) -> bool {
        false
    }

    fn has_css_transitions(
        &self,
        _context: &SharedStyleContext,
        _pseudo: Option<PseudoElement>,
    ) -> bool {
        false
    }

    fn shadow_root(&self) -> Option<&'a Node> {
        None
    }

    fn containing_shadow(&self) -> Option<&'a Node> {
        None
    }

    fn lang_attr(&self) -> Option<AtomString> {
        let value = self
            .info()
            .attributes
            .iter()
            .find(|(name, _)| &*name.0 == "lang");
        value.map(|(_, value)| AtomString::from(value.as_str()))
    }

    fn match_element_lang(
        &self,
        override_lang: Option<Option<AtomString>>,
        value: &style::selector_parser::Lang,
    ) -> bool {
        let lang = override_lang.unwrap_or_else(|| {
            std::iter::successors(Some(*self), TElement::traversal_parent)
                .find_map(|node| node.lang_attr())
        });
        let Some(lang) = lang else {
            return false;
        };
        let (lang, wanted) = (lang.to_ascii_lowercase(), value.to_ascii_lowercase());
        lang.strip_prefix(&wanted)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    }

    fn is_html_document_body_element(&self) -> bool {
        &*self.info().local == "body"
            && TElement::traversal_parent(self).is_some_and(|p| p.is_root())
    }

    fn get_attr(&self, attr: &LocalName, namespace: &Namespace) -> Option<String> {
        namespace.0.is_empty().then_some(())?;
        self.info()
            .attributes
            .iter()
            .find(|(name, _)| name == attr)
            .map(|(_, value)| value.clone())
    }

    fn synthesize_presentational_hints_for_legacy_attributes<'h, V>(&self, hints: &mut V)
    where
        V: selectors::sink::Push<ApplicableDeclarationBlock<'h>>,
        Self: 'h,
    {
        let node: &'a Node = self;
        if let Some(block) = &node.info().hints {
            hints.push(ApplicableDeclarationBlock::from_declarations(
                StyleSourceBorrow::from_declarations(block.borrow_arc()),
                CascadeLevel::new(CascadeOrigin::PresHints),
                LayerOrder::root(),
            ));
        }
    }

    fn local_name(&self) -> &web_atoms::LocalName {
        &self.info().local.0
    }

    fn namespace(&self) -> &web_atoms::Namespace {
        &self.info().namespace.0
    }

    fn query_container_size(
        &self,
        _display: &style::values::specified::Display,
    ) -> euclid::default::Size2D<Option<app_units::Au>> {
        let au = |v: f32| app_units::Au::from_f32_px(v);
        match self.info().container {
            Some((width, height)) => euclid::Size2D::new(Some(au(width)), Some(au(height))),
            None => Default::default(),
        }
    }

    fn has_selector_flags(&self, flags: ElementSelectorFlags) -> bool {
        self.flags.get().contains(flags)
    }

    fn relative_selector_search_direction(&self) -> ElementSelectorFlags {
        self.flags.get()
            & (ElementSelectorFlags::RELATIVE_SELECTOR_SEARCH_DIRECTION_ANCESTOR
                | ElementSelectorFlags::RELATIVE_SELECTOR_SEARCH_DIRECTION_SIBLING
                | ElementSelectorFlags::RELATIVE_SELECTOR_SEARCH_DIRECTION_ANCESTOR_SIBLING)
    }

    fn compute_layout_damage(_old: &ComputedValues, _new: &ComputedValues) -> RestyleDamage {
        RestyleDamage::default()
    }

    fn implicit_scope_for_sheet_in_shadow_root(
        _host: OpaqueElement,
        _index: usize,
    ) -> Option<ImplicitScopeRoot> {
        None
    }
}
