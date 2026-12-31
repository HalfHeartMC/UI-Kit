mod sink;

use html5ever::interface::QualName;
use html5ever::interface::TreeSink;
use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use html5ever::{LocalName, ParseOpts, ns, parse_document, parse_fragment};
use ui_diag::Diagnostic;
use ui_tree::{Namespace, NodeId, Tree};

use sink::Sink;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub input_bytes: usize,
    pub depth: usize,
    pub nodes: usize,
    pub attribute_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            input_bytes: 4 << 20,
            depth: 512,
            nodes: 100_000,
            attribute_bytes: 64 << 10,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub file: String,
    pub strict: bool,
    pub limits: Limits,
}

pub struct Parsed {
    pub tree: Tree,
    pub root: NodeId,
    pub diagnostics: Vec<Diagnostic>,
}

fn parse_options() -> ParseOpts {
    ParseOpts {
        tree_builder: TreeBuilderOpts {
            scripting_enabled: false,
            ..TreeBuilderOpts::default()
        },
        ..ParseOpts::default()
    }
}

fn clip<'a>(text: &'a str, options: &Options, sink: &Sink) -> &'a str {
    if text.len() <= options.limits.input_bytes {
        return text;
    }
    sink.limit("input is too large and was cut short");
    let mut end = options.limits.input_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

pub fn parse(text: &str, options: &Options) -> Parsed {
    let sink = Sink::new(options);
    let text = clip(text, options, &sink);
    parse_document(sink, parse_options()).one(text)
}

pub fn parse_in(text: &str, context: (Namespace, &str), options: &Options) -> Parsed {
    let namespace = match context.0 {
        Namespace::Html => ns!(html),
        Namespace::Svg => ns!(svg),
        Namespace::MathMl => ns!(mathml),
    };
    let name = QualName::new(None, namespace, LocalName::from(context.1));
    let sink = Sink::new(options);
    let text = clip(text, options, &sink);
    if context.0 == Namespace::Html && matches!(context.1, "style" | "script") {
        return raw_fragment(sink, text);
    }
    let without_nulls;
    let text = if context.0 == Namespace::Html && matches!(context.1, "textarea" | "title" | "xmp")
    {
        without_nulls = text.replace('\0', "");
        &without_nulls
    } else {
        text
    };
    let mut parsed = parse_fragment(sink, parse_options(), name, Vec::new(), false).one(text);
    let document = parsed.tree.document();
    parsed.root = parsed.tree.first_child(document).unwrap_or(document);
    parsed
}

fn raw_fragment(sink: Sink, text: &str) -> Parsed {
    let mut parsed = sink.finish();
    let tree = &mut parsed.tree;
    let root = tree.create_element(Namespace::Html, "html");
    let document = tree.document();
    tree.append(document, root);
    if !text.is_empty() {
        let node = tree.create_text(&text.replace("\r\n", "\n").replace('\r', "\n"));
        tree.append(root, node);
    }
    parsed.root = root;
    parsed
}
