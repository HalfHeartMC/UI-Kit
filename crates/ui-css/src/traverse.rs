use style::animation::DocumentAnimationSet;
use style::context::{
    RegisteredSpeculativePainter, RegisteredSpeculativePainters, SharedStyleContext, StyleContext,
};
use style::dom::{TElement, TNode};
use style::global_style_data::GLOBAL_STYLE_DATA;
use style::selector_parser::SnapshotMap;
use style::shared_lock::StylesheetGuards;
use style::stylist::Stylist;
use style::thread_state::{self, ThreadState};
use style::traversal::{DomTraversal, recalc_style_at};
use style::traversal_flags::TraversalFlags;
use ui_css_adapter::{Node, StyleDocument};

#[derive(Clone, Copy, Debug)]
pub struct Shortcuts {
    pub style_sharing: bool,
    pub bloom_filter: bool,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            style_sharing: true,
            bloom_filter: true,
        }
    }
}

struct NoPainters;

impl RegisteredSpeculativePainters for NoPainters {
    fn get(&self, _name: &style::Atom) -> Option<&dyn RegisteredSpeculativePainter> {
        None
    }
}

struct Recalc<'a> {
    context: SharedStyleContext<'a>,
}

impl<'a, 'dom> DomTraversal<&'dom Node> for Recalc<'a> {
    fn process_preorder<F: FnMut(&'dom Node)>(
        &self,
        context: &mut StyleContext<&'dom Node>,
        node: &'dom Node,
        note_child: F,
    ) {
        if let Some(element) = TNode::as_element(&node) {
            let mut data = unsafe { element.ensure_data() };
            recalc_style_at(self, context, element, &mut data, note_child);
            unsafe { element.unset_dirty_descendants() };
        }
    }

    fn needs_postorder_traversal() -> bool {
        false
    }

    fn process_postorder(&self, _context: &mut StyleContext<&'dom Node>, _node: &'dom Node) {
        unreachable!("there is no postorder step")
    }

    fn shared_context(&self) -> &SharedStyleContext<'_> {
        &self.context
    }
}

pub(crate) fn run(
    stylist: &mut Stylist,
    document: &StyleDocument,
    snapshots: &SnapshotMap,
    shortcuts: Shortcuts,
) {
    let Some(root) = document.root_element() else {
        return;
    };
    thread_state::enter(ThreadState::LAYOUT);
    let author = document.lock().read();
    let user_agent = document.lock().read();
    let guards = StylesheetGuards {
        author: &author,
        ua_or_user: &user_agent,
    };
    stylist.flush(&guards).process_style(root, Some(snapshots));
    let mut options = GLOBAL_STYLE_DATA.options.clone();
    options.disable_style_sharing_cache |= !shortcuts.style_sharing;
    options.disable_bloom_filter |= !shortcuts.bloom_filter;
    let context = SharedStyleContext {
        traversal_flags: TraversalFlags::empty(),
        stylist,
        options,
        guards,
        visited_styles_enabled: false,
        animations: DocumentAnimationSet::default(),
        current_time_for_animations: 0.0,
        snapshot_map: snapshots,
        registered_speculative_painters: &NoPainters,
    };
    let token = Recalc::pre_traverse(root, &context);
    if token.should_traverse() {
        let traversal = Recalc { context };
        style::driver::traverse_dom(&traversal, token, None);
    }
    thread_state::exit(ThreadState::LAYOUT);
}
