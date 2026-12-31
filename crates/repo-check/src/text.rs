use std::fs;
use std::path::Path;

#[derive(Clone, Copy)]
pub enum Language {
    Rust,
    Hash,
}

fn skip_quoted(bytes: &[u8], mut index: usize, quote: u8, escapes: bool) -> usize {
    while index < bytes.len() && bytes[index] != quote {
        index += if escapes && bytes[index] == b'\\' {
            2
        } else {
            1
        };
    }
    index + 1
}

fn raw_string_end(source: &str, index: usize) -> Option<usize> {
    let rest = source.as_bytes().get(index..)?;
    let hashes = rest
        .iter()
        .skip(1)
        .take_while(|&&byte| byte == b'#')
        .count();
    if rest.first() != Some(&b'r') || rest.get(1 + hashes) != Some(&b'"') {
        return None;
    }
    let body = index + 2 + hashes;
    let close = format!("\"{}", "#".repeat(hashes));
    let end = source.get(body..)?.find(&close);
    Some(end.map_or(source.len(), |found| body + found + close.len()))
}

fn character_end(source: &str, index: usize) -> usize {
    let rest = &source[index + 1..];
    if rest.starts_with('\\') {
        return skip_quoted(source.as_bytes(), index + 1, b'\'', true);
    }
    match rest.chars().next() {
        Some(first) if rest[first.len_utf8()..].starts_with('\'') => index + 2 + first.len_utf8(),
        _ => index + 1,
    }
}

pub fn comment_lines(source: &str, language: Language) -> Vec<usize> {
    let bytes = source.as_bytes();
    let mut lines = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let next = bytes.get(index + 1).copied();
        let comment = match language {
            Language::Rust => byte == b'/' && matches!(next, Some(b'/' | b'*')),
            Language::Hash => byte == b'#',
        };
        if comment {
            lines.push(1 + bytes[..index].iter().filter(|&&b| b == b'\n').count());
            let end = if next == Some(b'*') { "*/" } else { "\n" };
            index = source[index..]
                .find(end)
                .map_or(bytes.len(), |found| index + found + end.len());
            continue;
        }
        index = match (language, byte) {
            (_, b'"') => skip_quoted(bytes, index + 1, b'"', true),
            (Language::Hash, b'\'') => skip_quoted(bytes, index + 1, b'\'', false),
            (Language::Rust, b'\'') => character_end(source, index),
            (Language::Rust, b'r') => raw_string_end(source, index).unwrap_or(index + 1),
            _ => index + 1,
        };
    }
    lines
}

fn language(path: &Path) -> Option<Language> {
    let name = path.file_name()?.to_str()?;
    if name == "Dockerfile" {
        return Some(Language::Hash);
    }
    match path.extension()?.to_str()? {
        "rs" => Some(Language::Rust),
        "toml" | "yml" | "yaml" | "sh" => Some(Language::Hash),
        _ => None,
    }
}

pub fn problems(name: &str, source: &str, language: Language) -> Vec<String> {
    let mut found: Vec<String> = comment_lines(source, language)
        .into_iter()
        .map(|line| format!("{name}:{line}: comment"))
        .collect();
    for (number, line) in source.lines().enumerate() {
        if !line.is_ascii() {
            found.push(format!("{name}:{}: non-ASCII text", number + 1));
        }
    }
    found
}

pub fn check(root: &Path) -> std::io::Result<Vec<String>> {
    let exempt = fs::read_to_string(root.join("reference/lint-exempt.txt"))?;
    let mut pending = vec![root.to_path_buf()];
    let mut found = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let skipped = relative == "target"
                || relative == ".git"
                || exempt
                    .lines()
                    .any(|prefix| !prefix.is_empty() && relative.starts_with(prefix));
            if skipped {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else if let Some(language) = language(&path) {
                found.extend(problems(&relative, &fs::read_to_string(&path)?, language));
            }
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rust_comments() {
        let source = "let a = 1; // x\n/* y\n*/\n/// z\n";
        assert_eq!(comment_lines(source, Language::Rust), [1, 2, 4]);
    }

    #[test]
    fn ignores_markers_inside_literals() {
        let source = "let a = \"//\"; let b = r#\"/* \" \"#; let c = '\"'; fn f<'a>(x: &'a str) {}";
        assert!(comment_lines(source, Language::Rust).is_empty());
        assert!(comment_lines("key = \"#f00\"", Language::Hash).is_empty());
    }

    #[test]
    fn reports_non_ascii_and_hash_comments() {
        assert_eq!(
            problems("a.toml", "# x\nk = \"\u{e9}\"", Language::Hash).len(),
            2
        );
    }
}
