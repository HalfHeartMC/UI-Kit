use ui_markup::{Limits, Options, parse};
use ui_tree::{Mode, serialize_document};

fn limited(change: impl FnOnce(&mut Limits)) -> Options {
    let mut options = Options::default();
    change(&mut options.limits);
    options
}

#[test]
fn drops_script_text_and_keeps_handlers_raw() {
    let parsed = parse(
        "<button onclick=\"start_game\">x</button><script>bad()</script>",
        &Options::default(),
    );
    let html = serialize_document(&parsed.tree);
    assert!(html.contains("onclick=\"start_game\"") && html.contains("<script></script>"));
}

#[test]
fn records_the_document_mode() {
    let mode = |text| parse(text, &Options::default()).tree.mode;
    assert_eq!(mode("<!DOCTYPE html>"), Mode::Standards);
    assert_eq!(mode("<p>"), Mode::Quirks);
    let almost = "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"x\">";
    assert_eq!(mode(almost), Mode::AlmostStandards);
}

#[test]
fn strict_mode_reports_lines_without_changing_the_tree() {
    let text = "<!DOCTYPE html>\n<p>ok</p>\n</span>";
    let strict = Options {
        file: "a.html".into(),
        strict: true,
        ..Options::default()
    };
    let (loose, checked) = (parse(text, &Options::default()), parse(text, &strict));
    assert!(loose.diagnostics.is_empty());
    assert_eq!(checked.diagnostics[0].line, 3);
    assert_eq!(
        serialize_document(&loose.tree),
        serialize_document(&checked.tree)
    );
}

#[test]
fn limits_report_and_do_not_crash() {
    let deep = "<div>".repeat(5000);
    let parsed = parse(&deep, &limited(|l| l.depth = 16));
    let root = parsed.tree.document();
    let deepest = parsed
        .tree
        .descendants(root)
        .map(|id| parsed.tree.ancestors(id).count())
        .max();
    assert!(deepest <= Some(16));
    assert_eq!(parsed.diagnostics.len(), 1);

    let many = parse(&"<i></i>".repeat(100), &limited(|l| l.nodes = 10));
    assert!(many.tree.descendants(many.tree.document()).count() <= 10);
    assert_eq!(many.diagnostics.len(), 1);

    let long = parse("<p title=abcdef>", &limited(|l| l.attribute_bytes = 3));
    assert!(!serialize_document(&long.tree).contains("title"));

    let cut = parse("<p>\u{e9}\u{e9}</p>", &limited(|l| l.input_bytes = 4));
    assert_eq!(cut.diagnostics.len(), 1);
}

#[test]
fn random_tag_soup_never_panics() {
    let pieces = [
        "<",
        ">",
        "/",
        "=",
        "\"",
        " ",
        "!",
        "-",
        "&",
        "\0",
        "a",
        "b",
        "p",
        "table",
        "tr",
        "td",
        "svg",
        "math",
        "mi",
        "template",
        "select",
        "option",
        "frameset",
        "form",
        "script",
        "plaintext",
        "annotation-xml",
        "encoding",
        "text/html",
        "nobr",
        "li",
        "html",
        "body",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    let options = limited(|l| {
        l.depth = 32;
        l.nodes = 200;
    });
    for _ in 0..20_000 {
        let text: String = (0..next() % 60)
            .map(|_| pieces[next() % pieces.len()])
            .collect();
        let parsed = parse(&text, &options);
        serialize_document(&parsed.tree);
    }
}
