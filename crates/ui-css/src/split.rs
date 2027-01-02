fn skip(bytes: &[u8], index: usize) -> Option<usize> {
    match bytes[index] {
        b'/' if bytes.get(index + 1) == Some(&b'*') => {
            let end = bytes[index + 2..].windows(2).position(|pair| pair == b"*/");
            Some(end.map_or(bytes.len(), |found| index + found + 4))
        }
        quote @ (b'"' | b'\'') => {
            let mut next = index + 1;
            while next < bytes.len() && bytes[next] != quote {
                next += if bytes[next] == b'\\' { 2 } else { 1 };
            }
            Some((next + 1).min(bytes.len()))
        }
        _ => None,
    }
}

fn without_comments(sheet: &str) -> String {
    let bytes = sheet.as_bytes();
    let (mut kept, mut from, mut index) = (String::new(), 0, 0);
    while index < bytes.len() {
        match skip(bytes, index) {
            Some(end) => {
                if bytes[index] == b'/' {
                    kept.push_str(&sheet[from..index]);
                    from = end;
                }
                index = end;
            }
            None => index += 1,
        }
    }
    kept.push_str(&sheet[from..]);
    kept
}

fn selectors(prelude: &str) -> Vec<&str> {
    let bytes = prelude.as_bytes();
    let (mut parts, mut from, mut index, mut depth) = (Vec::new(), 0, 0, 0);
    while index < bytes.len() {
        if let Some(end) = skip(bytes, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(&prelude[from..index]);
                from = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    parts.push(&prelude[from..]);
    parts
}

fn closing(bytes: &[u8], open: usize) -> usize {
    let (mut index, mut depth) = (open, 0);
    while index < bytes.len() {
        if let Some(end) = skip(bytes, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return index + 1;
                }
            }
            _ => {}
        }
        index += 1;
    }
    bytes.len()
}

fn rules(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let (mut start, mut index) = (0, 0);
    while index < bytes.len() {
        if let Some(end) = skip(bytes, index) {
            index = end;
            continue;
        }
        match bytes[index] {
            b';' => {
                out.push_str(&text[start..=index]);
                start = index + 1;
            }
            b'{' => {
                let end = closing(bytes, index);
                let prelude = text[start..index].trim();
                let block = &text[index..end];
                if prelude.starts_with("@media") && block.len() >= 2 {
                    out.push_str(prelude);
                    out.push('{');
                    rules(&block[1..block.len() - 1], out);
                    out.push('}');
                } else if prelude.starts_with('@') || block[1..].contains('{') {
                    out.push_str(&text[start..end]);
                } else {
                    for selector in selectors(prelude) {
                        out.push_str(selector.trim());
                        out.push_str(block);
                        out.push('\n');
                    }
                }
                start = end;
                index = end;
                continue;
            }
            _ => {}
        }
        index += 1;
    }
    out.push_str(&text[start..]);
}

pub(crate) fn one_selector_per_rule(sheet: &str) -> String {
    let mut out = String::new();
    rules(&without_comments(sheet), &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_lists_but_not_inside_brackets() {
        let sheet = "/* a, b */ a, :is(b, c), [d=\",\"] { x: y }";
        let split = one_selector_per_rule(sheet);
        assert_eq!(split.matches("{ x: y }").count(), 3);
        assert!(split.contains(":is(b, c){"));
    }

    #[test]
    fn looks_inside_media_blocks() {
        let split = one_selector_per_rule("@namespace u; @media all { a, b { x: y } }");
        assert_eq!(split.matches("{ x: y }").count(), 2);
        assert!(split.starts_with("@namespace u;"));
    }
}
