mod device;
mod prefs;
mod resolved;
mod sheets;
mod traverse;

use style::context::QuirksMode;
use style::properties::{ComputedValues, PropertyId};
use style::servo_arc::Arc;
use style::shared_lock::SharedRwLock;
use style::stylesheets::{Origin, UrlExtraData};
use style::stylist::Stylist;
use ui_css_adapter::StyleDocument;
use ui_diag::Diagnostic;
use ui_tree::{Mode, NodeId, Tree};

pub use device::Viewport;
pub use sheets::{SheetRequest, sheet_requests};
pub use ui_css_adapter::HostData;

fn url() -> UrlExtraData {
    let url = url::Url::parse("about:blank").expect("a constant address");
    UrlExtraData::from(url)
}

pub struct Computed {
    style: Arc<ComputedValues>,
    flex_or_grid_item: bool,
}

impl Computed {
    pub fn value(&self, property: &str) -> Option<String> {
        let property = resolved::longhand_for(property);
        let id = PropertyId::parse_enabled_for_all_content(property).ok()?;
        let longhand = id.as_shorthand().err()?;
        let value = self.style.computed_value_to_string(longhand);
        Some(resolved::value(property, value, self.flex_or_grid_item))
    }
}

pub struct Styled {
    document: Box<StyleDocument>,
}

impl Styled {
    pub fn elements(&self) -> impl Iterator<Item = (NodeId, Option<Computed>)> {
        self.document.elements().map(|node| {
            let computed = node.style().map(|style| Computed {
                flex_or_grid_item: !style
                    .get_box()
                    .slow_clone_position()
                    .is_absolutely_positioned()
                    && node.parent_style().is_some_and(|parent| {
                        resolved::is_flex_or_grid(&parent.get_box().slow_clone_display())
                    }),
                style,
            });
            (node.source(), computed)
        })
    }

    pub fn computed(&self, id: NodeId) -> Option<Computed> {
        self.elements()
            .find(|(node, _)| *node == id)
            .and_then(|(_, computed)| computed)
    }
}

pub struct Engine {
    stylist: Stylist,
    lock: SharedRwLock,
    pub diagnostics: Vec<Diagnostic>,
}

impl Engine {
    pub fn new(viewport: Viewport, mode: Mode) -> Engine {
        prefs::enable();
        let quirks = match mode {
            Mode::Quirks => QuirksMode::Quirks,
            Mode::AlmostStandards => QuirksMode::LimitedQuirks,
            Mode::Standards => QuirksMode::NoQuirks,
        };
        let mut engine = Engine {
            stylist: Stylist::new(device::device(viewport, quirks), quirks),
            lock: SharedRwLock::new(),
            diagnostics: Vec::new(),
        };
        for text in sheets::user_agent(mode) {
            engine.append(text, Origin::UserAgent);
        }
        engine
    }

    fn append(&mut self, text: &str, origin: Origin) {
        let sheet = sheets::parse(text, origin, &self.lock, self.stylist.quirks_mode());
        self.stylist.append_stylesheet(sheet, &self.lock.read());
    }

    pub fn add_sheet(&mut self, name: &str, text: &str) {
        if text.contains("@import") {
            self.diagnostics.push(Diagnostic {
                severity: ui_diag::Severity::Warning,
                file: name.to_owned(),
                line: 1,
                message: "@import is not loaded yet".to_owned(),
            });
        }
        self.append(text, Origin::Author);
    }

    pub fn style(&mut self, tree: &Tree, host: &HostData) -> Styled {
        let document = StyleDocument::new(tree, host, self.lock.clone(), &url());
        traverse::run(&mut self.stylist, &document);
        Styled { document }
    }
}
