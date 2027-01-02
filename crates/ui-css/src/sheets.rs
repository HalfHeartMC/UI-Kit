use style::context::QuirksMode;
use style::media_queries::MediaList;
use style::servo_arc::Arc;
use style::shared_lock::SharedRwLock;
use style::stylesheets::{
    AllowImportRules, DocumentStyleSheet, Origin, Stylesheet, StylesheetLoader, UrlExtraData,
};
use ui_tree::{Mode, Tree};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetRequest {
    Inline(String),
    Linked(String),
}

pub fn sheet_requests(tree: &Tree) -> Vec<SheetRequest> {
    tree.descendants(tree.document())
        .filter_map(|id| match tree.name(id)? {
            "style" => {
                let text = tree.children(id).filter_map(|c| tree.text(c)).collect();
                Some(SheetRequest::Inline(text))
            }
            "link" => {
                let stylesheet = tree
                    .attribute(id, "rel")?
                    .split_ascii_whitespace()
                    .any(|word| word.eq_ignore_ascii_case("stylesheet"));
                let href = tree.attribute(id, "href")?;
                stylesheet.then(|| SheetRequest::Linked(href.to_owned()))
            }
            _ => None,
        })
        .collect()
}

const TRUE_ON_REFERENCE: [&str; 3] = [
    "not (-moz-pref(\"dom.headingoffset.enabled\"))",
    "not (-moz-platform: windows)",
    "-moz-pref(\"mathml.font_family_math.enabled\")",
];

fn reference_conditions(sheet: &str) -> String {
    TRUE_ON_REFERENCE
        .iter()
        .fold(sheet.to_owned(), |text, condition| {
            text.replace(&format!("@media {condition}"), "@media all")
        })
}

pub(crate) fn user_agent(mode: Mode) -> Vec<String> {
    let mut sheets = vec![
        include_str!("../ua/ua.css"),
        include_str!("../ua/html.css"),
        include_str!("../ua/forms.css"),
        include_str!("../ua/controls.css"),
        include_str!("../ua/svg.css"),
        include_str!("../ua/mathml.css"),
    ];
    if mode == Mode::Quirks {
        sheets.push(include_str!("../ua/quirk.css"));
    }
    sheets
        .into_iter()
        .map(|sheet| crate::split::one_selector_per_rule(&reference_conditions(sheet)))
        .collect()
}

pub(crate) fn parse(
    text: &str,
    url: UrlExtraData,
    origin: Origin,
    lock: &SharedRwLock,
    quirks: QuirksMode,
    loader: Option<&crate::import::Loader>,
) -> DocumentStyleSheet {
    let media = Arc::new(lock.wrap(MediaList::empty()));
    DocumentStyleSheet(Arc::new(Stylesheet::from_str(
        text,
        url,
        origin,
        media,
        lock.clone(),
        loader.map(|l| l as &dyn StylesheetLoader),
        None,
        quirks,
        AllowImportRules::Yes,
    )))
}
