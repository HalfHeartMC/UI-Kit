use crate::tree::{Kind, Namespace, NodeId, Tree};

const VOID: [&str; 18] = [
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];

const RAW: [&str; 7] = [
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

fn escape(out: &mut String, text: &str, attribute: bool) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

enum Step {
    Enter(NodeId),
    Close(NodeId),
}

fn push_children(tree: &Tree, id: NodeId, stack: &mut Vec<Step>) {
    let id = tree.contents(id).unwrap_or(id);
    let start = stack.len();
    stack.extend(tree.children(id).map(Step::Enter));
    stack[start..].reverse();
}

fn open(tree: &Tree, id: NodeId, out: &mut String, stack: &mut Vec<Step>) {
    let text = tree.text(id).unwrap_or("");
    match tree.kind(id) {
        Some(Kind::Element(namespace)) => {
            let name = tree.name(id).unwrap_or("");
            out.push('<');
            out.push_str(name);
            for attribute in tree.attributes(id) {
                out.push(' ');
                out.push_str(tree.atom_name(attribute.name));
                out.push_str("=\"");
                escape(out, &attribute.value, true);
                out.push('"');
            }
            out.push('>');
            if namespace == Namespace::Html && VOID.contains(&name) {
                return;
            }
            stack.push(Step::Close(id));
            push_children(tree, id, stack);
        }
        Some(Kind::Text) => {
            let raw = tree.parent(id).is_some_and(|parent| {
                tree.kind(parent) == Some(Kind::Element(Namespace::Html))
                    && tree.name(parent).is_some_and(|name| RAW.contains(&name))
            });
            if raw {
                out.push_str(text);
            } else {
                escape(out, text, false);
            }
        }
        Some(Kind::Comment) => {
            out.push_str("<!--");
            out.push_str(text);
            out.push_str("-->");
        }
        Some(Kind::Doctype) => {
            out.push_str("<!DOCTYPE ");
            out.push_str(text);
            out.push('>');
        }
        Some(Kind::Document | Kind::Fragment) => push_children(tree, id, stack),
        None => {}
    }
}

fn write(tree: &Tree, mut stack: Vec<Step>) -> String {
    let mut out = String::new();
    while let Some(step) = stack.pop() {
        match step {
            Step::Enter(id) => open(tree, id, &mut out, &mut stack),
            Step::Close(id) => {
                out.push_str("</");
                out.push_str(tree.name(id).unwrap_or(""));
                out.push('>');
            }
        }
    }
    out
}

pub fn outer_html(tree: &Tree, id: NodeId) -> String {
    write(tree, vec![Step::Enter(id)])
}

pub fn inner_html(tree: &Tree, id: NodeId) -> String {
    let mut stack = Vec::new();
    push_children(tree, id, &mut stack);
    write(tree, stack)
}

pub fn serialize_document(tree: &Tree) -> String {
    inner_html(tree, tree.document())
}
