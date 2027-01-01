mod device;
mod import;
mod prefs;
mod resolved;
mod sheets;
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
pub use ui_css_adapter::HostData;

const BASE: &str = "asset:///";

fn url_for(name: &str) -> UrlExtraData {
    let base = url::Url::parse(BASE).expect("a constant address");
    let url = base.join(name).unwrap_or(base);
    UrlExtraData::from(url)
}

fn url() -> UrlExtraData {
    url_for("")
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
    pub share_styles: bool,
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
            share_styles: true,
            diagnostics: Vec::new(),
        };
        for text in sheets::user_agent(mode) {
            engine.append(text, Origin::UserAgent);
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

    pub fn add_sheet(&mut self, name: &str, text: &str, source: &dyn AssetSource) {
        let before = self.diagnostics.len();
        self.append_with(text, url_for(name), Origin::Author, Some(source));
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
        let document = StyleDocument::new(tree, host, self.lock.clone(), &url());
        let share = self.share_styles;
        traverse::run(&mut self.stylist, &document, &SnapshotMap::new(), share);
        Styled { document }
    }

    pub fn update(&mut self, styled: &mut Styled, tree: &Tree, host: &HostData) -> usize {
        let before: Vec<_> = styled
            .document
            .elements()
            .map(|node| node.style())
            .collect();
        let next = StyleDocument::new(tree, host, self.lock.clone(), &url());
        let Some(snapshots) = styled.document.apply(next) else {
            *styled = self.style(tree, host);
            return styled.document.elements().count();
        };
        let share = self.share_styles;
        traverse::run(&mut self.stylist, &styled.document, &snapshots, share);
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
