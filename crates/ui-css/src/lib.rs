mod device;
mod import;
mod prefs;
mod resolved;
mod sheets;
mod split;
mod traverse;

use style::context::QuirksMode;
use style::properties::{ComputedValues, PropertyId};
use style::selector_parser::SnapshotMap;
use style::servo_arc::Arc;
use style::shared_lock::SharedRwLock;
use style::stylesheets::{Origin, UrlExtraData};
use style::stylist::Stylist;
use ui_asset_api::AssetSource;
use ui_css_adapter::StyleDocument;
use ui_diag::Diagnostic;
use ui_tree::{Mode, NodeId, Tree};

pub use device::Viewport;
pub use sheets::{SheetRequest, sheet_requests};
pub use traverse::Shortcuts;
pub use ui_css_adapter::HostData;

const BASE: &str = "asset:///";

fn asset_name(url: &str) -> &str {
    if let Some(name) = url.strip_prefix(BASE) {
        return name;
    }
    match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |slash| &rest[slash..]),
        None => url,
    }
}

fn url() -> UrlExtraData {
    UrlExtraData::from(url::Url::parse(BASE).expect("a constant address"))
}

pub struct Computed {
    flex_or_grid_item: bool,
    style: Arc<ComputedValues>,
}

impl Computed {
    pub fn value(&self, property: &str) -> Option<String> {
        let property = resolved::longhand_for(property);
        let value = self.raw(property)?;
        Some(resolved::value(self, property, value))
    }

    fn raw(&self, property: &str) -> Option<String> {
        let id = PropertyId::parse_enabled_for_all_content(property).ok()?;
        let longhand = id.as_shorthand().err()?;
        Some(self.style.computed_value_to_string(longhand))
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
    pub shortcuts: Shortcuts,
    base: String,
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
            shortcuts: Shortcuts::default(),
            base: BASE.to_owned(),
            diagnostics: Vec::new(),
        };
        for text in sheets::user_agent(mode) {
            engine.append(&text, Origin::UserAgent);
        }
        engine
    }

    fn append(&mut self, text: &str, origin: Origin) {
        self.append_with(text, url(), origin, None);
    }

    fn append_with(
        &mut self,
        text: &str,
        url: UrlExtraData,
        origin: Origin,
        source: Option<&dyn AssetSource>,
    ) {
        let quirks = self.stylist.quirks_mode();
        let loader = source.map(|source| import::Loader::new(source, quirks));
        let sheet = sheets::parse(text, url, origin, &self.lock, quirks, loader.as_ref());
        if let Some(loader) = loader {
            self.diagnostics.append(&mut loader.into_diagnostics());
        }
        self.stylist.append_stylesheet(sheet, &self.lock.read());
    }

    pub fn set_base(&mut self, address: &str) {
        address.clone_into(&mut self.base);
    }

    fn address(&self, name: &str) -> UrlExtraData {
        let base = url::Url::parse(&self.base).or_else(|_| url::Url::parse(BASE));
        let base = base.expect("a constant address");
        UrlExtraData::from(base.join(name).unwrap_or(base))
    }

    pub fn add_sheet(&mut self, name: &str, text: &str, source: &dyn AssetSource) {
        let before = self.diagnostics.len();
        let address = self.address(name);
        self.append_with(text, address, Origin::Author, Some(source));
        for diagnostic in &mut self.diagnostics[before..] {
            diagnostic.file = name.to_owned();
        }
    }

    pub fn add_document_sheets(&mut self, tree: &Tree, source: &dyn AssetSource) {
        for request in sheet_requests(tree) {
            match request {
                SheetRequest::Inline(text) => self.add_sheet("style", &text, source),
                SheetRequest::Linked(href) => match source.load(&href) {
                    Ok(bytes) => {
                        self.add_sheet(&href, &String::from_utf8_lossy(&bytes), source);
                    }
                    Err(error) => self.diagnostics.push(Diagnostic {
                        severity: ui_diag::Severity::Warning,
                        file: href,
                        line: 1,
                        message: error.to_string(),
                    }),
                },
            }
        }
    }

    pub fn style(&mut self, tree: &Tree, host: &HostData) -> Styled {
        let document = StyleDocument::new(tree, host, self.lock.clone(), &self.address(""));
        let shortcuts = self.shortcuts;
        traverse::run(&mut self.stylist, &document, &SnapshotMap::new(), shortcuts);
        Styled { document }
    }

    pub fn update(&mut self, styled: &mut Styled, tree: &Tree, host: &HostData) -> usize {
        let mut next = StyleDocument::new(tree, host, self.lock.clone(), &self.address(""));
        let snapshots = next.adopt(&styled.document);
        let before: Vec<_> = next.elements().map(|node| node.style()).collect();
        let shortcuts = self.shortcuts;
        traverse::run(&mut self.stylist, &next, &snapshots, shortcuts);
        styled.document = next;
        styled
            .document
            .elements()
            .zip(before)
            .filter(|(node, old)| match (node.style(), old) {
                (Some(new), Some(old)) => !Arc::ptr_eq(&new, old),
                (new, old) => new.is_some() != old.is_some(),
            })
            .count()
    }
}
