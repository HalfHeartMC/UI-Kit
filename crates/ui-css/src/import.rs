use std::cell::{Cell, RefCell};

use cssparser::SourceLocation;
use style::context::QuirksMode;
use style::media_queries::MediaList;
use style::servo_arc::Arc;
use style::shared_lock::{Locked, SharedRwLock};
use style::stylesheets::import_rule::{ImportLayer, ImportSheet, ImportSupportsCondition};
use style::stylesheets::{AllowImportRules, ImportRule, Origin, Stylesheet, StylesheetLoader};
use style::values::CssUrl;
use ui_asset_api::AssetSource;
use ui_diag::{Diagnostic, Severity};

const DEEPEST: u32 = 8;

pub(crate) struct Loader<'a> {
    source: &'a dyn AssetSource,
    quirks: QuirksMode,
    depth: Cell<u32>,
    diagnostics: RefCell<Vec<Diagnostic>>,
}

impl<'a> Loader<'a> {
    pub fn new(source: &'a dyn AssetSource, quirks: QuirksMode) -> Loader<'a> {
        Loader {
            source,
            quirks,
            depth: Cell::new(0),
            diagnostics: RefCell::new(Vec::new()),
        }
    }

    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics.into_inner()
    }

    fn text(&self, name: &str) -> String {
        let problem = if self.depth.get() >= DEEPEST {
            format!("@import of {name} is nested too deeply")
        } else {
            match self.source.load(name) {
                Ok(bytes) => return String::from_utf8_lossy(&bytes).into_owned(),
                Err(error) => error.to_string(),
            }
        };
        self.diagnostics.borrow_mut().push(Diagnostic {
            severity: Severity::Warning,
            file: name.to_owned(),
            line: 1,
            message: problem,
        });
        String::new()
    }
}

impl StylesheetLoader for Loader<'_> {
    fn request_stylesheet(
        &self,
        url: CssUrl,
        location: SourceLocation,
        lock: &SharedRwLock,
        media: Arc<Locked<MediaList>>,
        supports: Option<ImportSupportsCondition>,
        layer: ImportLayer,
    ) -> Arc<Locked<ImportRule>> {
        let name = url
            .as_str()
            .strip_prefix(crate::BASE)
            .unwrap_or(url.as_str());
        let text = self.text(name);
        self.depth.set(self.depth.get() + 1);
        let sheet = Stylesheet::from_str(
            &text,
            crate::url_for(name),
            Origin::Author,
            media,
            lock.clone(),
            Some(self),
            None,
            self.quirks,
            AllowImportRules::Yes,
        );
        self.depth.set(self.depth.get() - 1);
        Arc::new(lock.wrap(ImportRule {
            url,
            stylesheet: ImportSheet::Sheet(Arc::new(sheet)),
            supports,
            layer,
            source_location: location,
        }))
    }
}
