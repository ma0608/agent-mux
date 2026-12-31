//! Offline, language-aware declaration search. Imports are ranking hints, never
//! paths to open: only files discovered under the selected root are searched.
use crate::project_files::read_text;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs;
use std::path::Path;

const MAX_ENTRIES: usize = 24_000;
const MAX_FILES: usize = 3_000;
const MAX_BYTES: usize = 48 * 1024 * 1024;
const MAX_TOKENS: usize = 128_000;
const MAX_RESULTS: usize = 40;

#[derive(Debug, Serialize)]
pub(crate) struct Definition {
    pub path: String,
    pub line: usize,
    pub preview: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    Rust,
    Script,
    Python,
    Go,
    C,
    Java,
    CSharp,
    Kotlin,
    Swift,
    Php,
}

impl Language {
    fn of(path: &str) -> Option<Self> {
        Some(match path.rsplit_once('.')?.1 {
            "rs" => Self::Rust,
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => Self::Script,
            "py" | "pyi" | "pyw" => Self::Python,
            "go" => Self::Go,
            "c" | "cc" | "cpp" | "cxx" | "h" | "hpp" | "hh" | "hxx" => Self::C,
            "java" => Self::Java,
            "cs" => Self::CSharp,
            "kt" | "kts" => Self::Kotlin,
            "swift" => Self::Swift,
            "php" => Self::Php,
            _ => return None,
        })
    }
}

fn identifier_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}

fn identifier(c: char) -> bool {
    identifier_start(c) || c.is_numeric()
}

// Keep strings as a single opaque token (import paths need the spelling),
// discard comments, and link delimiter pairs for e.g. Go method receivers.
struct Token<'a> {
    word: &'a str,
    line: usize,
    parent: Option<usize>,
    mate: Option<usize>,
}

fn word<'a>(tokens: &[Token<'a>], index: usize) -> &'a str {
    tokens.get(index).map_or("", |token| token.word)
}

fn quoted_end(s: &str, delimiter: &str, raw: bool) -> usize {
    let bytes = s.as_bytes();
    let mut i = delimiter.len();
    while i < bytes.len() {
        if bytes[i..].starts_with(delimiter.as_bytes()) {
            return i + delimiter.len();
        }
        i += if !raw && bytes[i] == b'\\' { 2 } else { 1 };
    }
    bytes.len()
}

fn token_len(s: &str, lang: Language) -> (usize, bool) {
    use Language::*;
    let c = s.chars().next().unwrap();
    if c.is_whitespace() {
        return (c.len_utf8(), false);
    }
    if (lang != Python && s.starts_with("//")) || (matches!(lang, Python | Php) && c == '#') {
        return (s.find('\n').unwrap_or(s.len()), false);
    }
    if lang != Python && s.starts_with("/*") {
        let mut depth = 1;
        let mut i = 2;
        while i < s.len() {
            let tail = &s.as_bytes()[i..];
            if tail.starts_with(b"*/") {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    break;
                }
            } else if lang == Rust && tail.starts_with(b"/*") {
                depth += 1;
                i += 2;
            } else {
                i += 1;
            }
        }
        return (i, false);
    }
    if lang == Rust {
        if let Some(rest) = s.strip_prefix("br").or_else(|| s.strip_prefix('r')) {
            let hashes = rest.bytes().take_while(|&b| b == b'#').count();
            if let Some(body) = rest[hashes..].strip_prefix('"') {
                let delim = &rest[..hashes];
                for (i, _) in body.match_indices('"') {
                    if body[i + 1..].starts_with(delim) {
                        return (s.len() - body.len() + i + 1 + hashes, true);
                    }
                }
                return (s.len(), true);
            }
        }
        // A lifetime such as 'a isn't the beginning of a character literal.
        if let Some(rest) = s.strip_prefix('\'')
            && let Some(first) = rest.chars().next()
            && identifier_start(first)
            && !rest[first.len_utf8()..].starts_with('\'')
        {
            return (1, true);
        }
    }
    if matches!(c, '\'' | '"' | '`') {
        let n = if lang == Python && (s.starts_with("\"\"\"") || s.starts_with("'''")) {
            3
        } else {
            1
        };
        return (quoted_end(s, &s[..n], lang == Go && c == '`'), true);
    }
    if identifier(c) {
        return (s.find(|ch| !identifier(ch)).unwrap_or(s.len()), true);
    }
    if s.starts_with("::") || s.starts_with(":=") || s.starts_with("==") || s.starts_with("=>") {
        return (2, true);
    }
    (c.len_utf8(), true)
}

fn tokenize(mut text: &str, lang: Language) -> Vec<Token<'_>> {
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut parent = None;
    let mut line = 1;
    while !text.is_empty() && tokens.len() < MAX_TOKENS {
        let (len, keep) = token_len(text, lang);
        let (part, rest) = text.split_at(len);
        if keep {
            let index = tokens.len();
            tokens.push(Token {
                word: part,
                line,
                parent,
                mate: None,
            });
            match part {
                "(" | "[" | "{" => parent = Some(index),
                ")" | "]" | "}" => {
                    if let Some(open) = parent.take() {
                        tokens[index].mate = Some(open);
                        tokens[open].mate = Some(index);
                        parent = tokens[open].parent;
                    }
                }
                _ => {}
            }
        }
        line += part.bytes().filter(|&b| b == b'\n').count();
        text = rest;
    }
    tokens
}

fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

struct Import<'a> {
    module: String,
    original: &'a str,
    default: bool,
    exact: bool,
}

impl Import<'_> {
    fn matches(&self, path: &str, lang: Language) -> bool {
        let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
        let module = match lang {
            Language::Go => directory(path),
            Language::Rust => stem.strip_suffix("/mod").unwrap_or(stem),
            Language::Script => stem.strip_suffix("/index").unwrap_or(stem),
            Language::Python => stem.strip_suffix("/__init__").unwrap_or(stem),
            _ => stem,
        };
        module == self.module
            || (lang != Language::Go && stem == self.module)
            || (!self.exact
                && module
                    .strip_suffix(self.module.as_str())
                    .is_some_and(|prefix| prefix.ends_with('/')))
    }
}

fn module_path(source: &str, path: &str) -> (String, bool) {
    if !path.starts_with('.') {
        return (path.trim_start_matches("@/").to_owned(), false);
    }
    let mut dir = directory(source);
    let mut tail = path.trim_start_matches("./");
    while let Some(rest) = tail.strip_prefix("../") {
        dir = directory(dir);
        tail = rest;
    }
    (
        if dir.is_empty() {
            tail.to_owned()
        } else {
            format!("{dir}/{tail}")
        },
        true,
    )
}

fn unquote(s: &str) -> Option<&str> {
    let quote = s.chars().next()?;
    if matches!(quote, '\'' | '"' | '`') {
        s[1..].strip_suffix(quote)
    } else {
        None
    }
}

// Map the name visible at the call site to the spelling in its defining file.
// A qualifier (e.g. pkg.Open) identifies the module, not the declaration name.
fn imported<'a>(
    tokens: &[Token<'a>],
    lang: Language,
    source: &str,
    line: usize,
    symbol: &'a str,
) -> Option<Import<'a>> {
    use Language::*;
    if !matches!(lang, Rust | Script | Python | Go) {
        return None;
    }
    let at = |i| word(tokens, i);
    let qualifier = tokens.iter().enumerate().find_map(|(i, t)| {
        (t.line == line && t.word == symbol && i >= 2 && matches!(at(i - 1), "." | "::"))
            .then(|| at(i - 2))
    });
    let binding = qualifier.unwrap_or(symbol);
    for (i, t) in tokens.iter().enumerate() {
        // Bound malformed or unfinished import clauses independently of file size.
        let end = (i + 256).min(tokens.len());
        match (lang, t.word) {
            (Rust, "use") => {
                let mut parts = Vec::new();
                let mut groups = Vec::new();
                for j in i + 1..end {
                    match at(j) {
                        ";" => break,
                        "{" => groups.push(parts.len()),
                        "}" => parts.truncate(groups.pop().unwrap_or(0)),
                        "," => parts.truncate(groups.last().copied().unwrap_or(0)),
                        "::" | "as" | "crate" | "self" | "super" => {}
                        name => {
                            if name == binding {
                                let aliased = at(j - 1) == "as";
                                let original = if aliased { at(j - 2) } else { name };
                                // In `use crate::file::Type; Type::new()`, Type
                                // belongs to file.rs rather than file/Type.rs.
                                let module = qualifier.is_some()
                                    && !original.starts_with(char::is_uppercase);
                                if module && !aliased {
                                    parts.push(name);
                                } else if !module && aliased {
                                    parts.pop();
                                }
                                if !parts.is_empty() {
                                    return Some(Import {
                                        module: parts.join("/"),
                                        original: if qualifier.is_some() {
                                            symbol
                                        } else {
                                            original
                                        },
                                        default: false,
                                        exact: false,
                                    });
                                }
                            }
                            parts.push(name);
                        }
                    }
                }
            }
            (Script, "import") => {
                let Some(from) = (i + 1..end)
                    .take_while(|&j| at(j) != ";")
                    .find(|&j| at(j) == "from")
                else {
                    continue;
                };
                let Some(path) = unquote(at(from + 1)) else {
                    continue;
                };
                for j in i + 1..from {
                    if at(j) != binding || at(j + 1) == "as" {
                        continue;
                    }
                    let path = if Language::of(path) == Some(Script) {
                        path.rsplit_once('.').unwrap().0
                    } else {
                        path
                    };
                    let (module, exact) = module_path(source, path);
                    let original = if at(j - 1) == "as" && qualifier.is_none() {
                        at(j - 2)
                    } else {
                        symbol
                    };
                    return Some(Import {
                        module,
                        original,
                        default: j == i + 1 && qualifier.is_none(),
                        exact,
                    });
                }
            }
            (Python, "from") => {
                let Some(split) = (i + 1..end)
                    .take_while(|&j| tokens[j].line == t.line)
                    .find(|&j| at(j) == "import")
                else {
                    continue;
                };
                let mut start = i + 1;
                while at(start) == "." {
                    start += 1;
                }
                let mut parts: Vec<_> = (start..split).map(at).filter(|&s| s != ".").collect();
                for j in split + 1..end {
                    if tokens[j].line != t.line && tokens[j].parent.is_none() {
                        break;
                    }
                    if at(j) == binding && at(j + 1) != "as" {
                        let name = if at(j - 1) == "as" {
                            at(j - 2)
                        } else {
                            binding
                        };
                        if qualifier.is_some() {
                            parts.push(name);
                        }
                        let mut path = match start - i - 1 {
                            0 => String::new(),
                            1 => "./".to_owned(),
                            n => "../".repeat(n - 1),
                        };
                        path.push_str(&parts.join("/"));
                        let (module, exact) = module_path(source, &path);
                        return Some(Import {
                            module,
                            original: if qualifier.is_some() { symbol } else { name },
                            default: false,
                            exact,
                        });
                    }
                }
            }
            (Python, "import") if qualifier.is_some() => {
                let mut module = Vec::new();
                for j in i + 1..end {
                    if tokens[j].line != t.line || at(j) == ";" {
                        break;
                    }
                    match at(j) {
                        "." | "as" => continue,
                        "," => module.clear(),
                        name => {
                            if at(j - 1) != "as" {
                                module.push(name);
                            }
                            if name == binding && !matches!(at(j + 1), "as" | ".") {
                                return Some(Import {
                                    module: module.join("/"),
                                    original: symbol,
                                    default: false,
                                    exact: false,
                                });
                            }
                        }
                    }
                }
            }
            (Go, "import") if qualifier.is_some() => {
                let stop = tokens
                    .get(i + 1)
                    .and_then(|t| t.mate)
                    .unwrap_or(i + 3)
                    .min(end);
                for j in i + 1..stop {
                    if let Some(path) = unquote(at(j))
                        && let Some(package) = path.rsplit('/').next()
                        && (package == binding || at(j - 1) == binding)
                    {
                        return Some(Import {
                            module: package.to_owned(),
                            original: symbol,
                            default: false,
                            exact: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    let module = qualifier.filter(|s| !matches!(*s, "self" | "this" | "Self" | "super"))?;
    Some(Import {
        module: module.to_owned(),
        original: symbol,
        default: false,
        exact: false,
    })
}

// A local must be inside a block that still encloses the query. Do not let
// declarations inside a previous function shadow a name in this one.
fn in_scope(tokens: &[Token<'_>], i: usize, line: usize) -> bool {
    tokens[i].line <= line
        && tokens[i]
            .parent
            .is_none_or(|open| tokens[open].mate.is_none_or(|end| tokens[end].line >= line))
}

fn parameter(tokens: &[Token<'_>], i: usize, lang: Language, line: usize) -> bool {
    use Language::*;
    let Some(open) = tokens[i].parent else {
        return false;
    };
    let at = |n| word(tokens, n);
    if at(open) != "(" || open < 2 || !matches!(at(i - 1), "(" | "," | "mut") {
        return false;
    }
    let Some(close) = tokens[open].mate else {
        return false;
    };
    let function = match lang {
        Rust => at(open - 2) == "fn" && at(i + 1) == ":",
        Script => at(open - 2) == "function" || at(close + 1) == "=>",
        Go => at(open - 2) == "func",
        Python => return at(open - 2) == "def" && tokens[i].line <= line,
        _ => false,
    };
    if !function || tokens[i].line > line {
        return false;
    }
    // Only advance over the result type, not into the next declaration.
    for j in close + 1..(close + 32).min(tokens.len()) {
        match at(j) {
            "{" => return tokens[j].mate.is_none_or(|end| tokens[end].line >= line),
            ";" | "fn" | "func" | "function" => break,
            "=>" if at(j + 1) != "{" => return tokens[j].line == line,
            _ => {}
        }
    }
    false
}

fn is_declaration(tokens: &[Token<'_>], i: usize, lang: Language, local: bool) -> bool {
    use Language::*;
    let at = |n| word(tokens, n);
    let prev = at(i.wrapping_sub(1));
    let before = at(i.wrapping_sub(2));
    let next = at(i + 1);
    let first = i == 0 || tokens[i - 1].line != tokens[i].line;
    let parent = tokens[i].parent;
    match lang {
        Rust => {
            matches!(
                prev,
                "fn" | "struct" | "enum" | "union" | "trait" | "type" | "mod" | "macro"
            ) || (matches!(prev, "const" | "static") && matches!(next, ":" | "="))
                || (prev == "mut" && before == "static")
                || (prev == "!" && before == "macro_rules")
                || (local
                    && (prev == "let" || (prev == "mut" && before == "let"))
                    && !matches!(next, "(" | "::" | "{"))
                || parent.is_some_and(|open| {
                    at(open) == "{"
                        && open >= 2
                        && match at(open - 2) {
                            "enum" => matches!(prev, "{" | "," | "]"),
                            "struct" | "union" => {
                                next == ":" && matches!(prev, "{" | "," | "pub" | "]" | ")")
                            }
                            _ => false,
                        }
                })
        }
        Python => matches!(prev, "def" | "class") || (first && matches!(next, "=" | ":")),
        Go => {
            matches!(prev, "func" | "type" | "var" | "const")
                || (prev == ")"
                    && tokens[i - 1]
                        .mate
                        .is_some_and(|open| open > 0 && at(open - 1) == "func")
                    && next == "(")
                || (first
                    && parent.is_some_and(|open| {
                        open > 0
                            && at(open) == "("
                            && matches!(at(open - 1), "type" | "const" | "var")
                    }))
                || (local && next == ":=")
        }
        Script => {
            matches!(
                prev,
                "function" | "class" | "interface" | "enum" | "namespace"
            ) || (prev == "*" && before == "function")
                || (prev == "type" && matches!(next, "=" | "<"))
                || (matches!(prev, "const" | "let" | "var") && (parent.is_none() || local))
                || (next == "("
                    && !matches!(at(i), "if" | "for" | "while" | "switch" | "catch" | "with")
                    && matches!(
                        prev,
                        "{" | "}"
                            | ","
                            | ";"
                            | "static"
                            | "get"
                            | "set"
                            | "public"
                            | "private"
                            | "protected"
                            | "async"
                    )
                    && tokens[i + 1]
                        .mate
                        .is_some_and(|close| matches!(at(close + 1), "{" | ":")))
        }
        Kotlin => matches!(
            prev,
            "class" | "object" | "interface" | "fun" | "val" | "var" | "typealias"
        ),
        Swift => matches!(
            prev,
            "class" | "struct" | "enum" | "protocol" | "func" | "let" | "var" | "typealias"
        ),
        Php => matches!(
            prev,
            "class" | "interface" | "trait" | "function" | "const" | "enum"
        ),
        C | Java | CSharp => {
            (matches!(
                prev,
                "class" | "struct" | "union" | "enum" | "interface" | "record"
            ) && matches!(
                next,
                "{" | ":" | "extends" | "implements" | "<" | "(" | "final"
            )) || (prev == "define" && before == "#")
                || (next == "("
                    && !matches!(prev, "." | "new" | "return" | "=" | "(" | ",")
                    && !matches!(at(i), "if" | "for" | "while" | "switch" | "catch" | "using")
                    && tokens[i + 1].mate.is_some_and(|close| {
                        matches!(at(close + 1), "{" | "const" | "override" | "=>")
                    }))
        }
    }
}

fn skip_dir(name: &str, lang: Language) -> bool {
    // `src/bin` contains Rust entry points, not generated binaries.
    name.starts_with('.')
        || (lang != Language::Rust && name.eq_ignore_ascii_case("bin"))
        || [
            "target",
            "vendor",
            "node_modules",
            "build",
            "dist",
            "out",
            "obj",
            "coverage",
            "generated",
            "__pycache__",
            "venv",
            "Pods",
        ]
        .iter()
        .any(|dir| name.eq_ignore_ascii_case(dir))
}

fn candidates(
    root: &Path,
    source: &str,
    lang: Language,
    import: Option<&Import<'_>>,
) -> Vec<(u8, String)> {
    let mut files = Vec::new();
    let mut dirs = VecDeque::from([(String::new(), 0)]);
    let mut remaining = MAX_ENTRIES;
    while let Some((dir, depth)) = dirs.pop_front() {
        let Ok(entries) = fs::read_dir(root.join(&dir)) else {
            continue;
        };
        for entry in entries.take(remaining) {
            remaining -= 1;
            let Ok(entry) = entry else { continue };
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() || name.contains(['/', '\\', ':']) {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                // Junctions are reparse points too, not necessarily symlinks.
                let Ok(meta) = entry.metadata() else { continue };
                if meta.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            if kind.is_dir() && depth < 24 && !skip_dir(&name, lang) {
                let child = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                dirs.push_back((child, depth + 1));
            } else if kind.is_file()
                && Language::of(&name) == Some(lang)
                && !name.contains(".min.")
                && !name.contains(".generated.")
                && !name.ends_with(".g.cs")
            {
                let path = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                if path == source {
                    continue;
                }
                let rank = if import.is_some_and(|hint| hint.matches(&path, lang)) {
                    1
                } else if dir == directory(source) {
                    2
                } else {
                    3
                };
                files.push((rank, path));
            }
        }
        if remaining == 0 {
            break;
        }
    }
    files.sort_unstable();
    files
}

pub(crate) fn lookup(
    root: &Path,
    relative: &str,
    line: usize,
    symbol: &str,
) -> Result<Vec<Definition>, &'static str> {
    if line == 0
        || symbol.len() > 512
        || !symbol.starts_with(identifier_start)
        || !symbol.chars().all(identifier)
    {
        return Err("invalid");
    }
    let source = read_text(root, relative)?;
    if source.lines().nth(line - 1).is_none() {
        return Err("invalid");
    }
    let Some(lang) = Language::of(relative) else {
        return Ok(Vec::new());
    };
    let normalized;
    let path = if relative.contains('\\') {
        normalized = relative.replace('\\', "/");
        normalized.as_str()
    } else {
        relative
    };
    let tokens = tokenize(&source, lang);
    let import = imported(&tokens, lang, path, line, symbol);
    let mut results = Vec::new();
    let mut collect = |file: &str, text: &str, tokens: &[Token<'_>], rank: u8| {
        let imported = import.as_ref().filter(|_| rank == 1);
        let name = imported.map_or(symbol, |hint| hint.original);
        let mut lines = text.lines().enumerate();
        let mut last = 0;
        for (i, token) in tokens.iter().enumerate() {
            if token.line == last {
                continue;
            }
            let default = imported.is_some_and(|hint| hint.default)
                && token.word == "default"
                && i > 0
                && tokens[i - 1].word == "export";
            if !default && token.word != name {
                continue;
            }
            let local = rank == 0 && in_scope(tokens, i, line);
            if !default
                && !is_declaration(tokens, i, lang, local)
                && !(rank == 0 && parameter(tokens, i, lang, line))
            {
                continue;
            }
            let Some((_, preview)) = lines.find(|(n, _)| *n + 1 == token.line) else {
                break;
            };
            last = token.line;
            if lang == Language::Python
                && !local
                && preview.starts_with(char::is_whitespace)
                && !matches!(word(tokens, i.wrapping_sub(1)), "def" | "class")
            {
                continue;
            }
            results.push(Definition {
                path: file.to_owned(),
                line: token.line,
                preview: preview.trim().chars().take(180).collect(),
            });
            if results.len() >= MAX_RESULTS {
                break;
            }
        }
        results.len() == MAX_RESULTS
    };
    if !collect(path, &source, &tokens, 0) {
        let mut bytes = 0;
        for (rank, file) in candidates(root, path, lang, import.as_ref())
            .into_iter()
            .take(MAX_FILES)
        {
            if bytes >= MAX_BYTES {
                break;
            }
            let Ok(text) = read_text(root, &file) else {
                continue;
            };
            bytes += text.len();
            let hint = import.as_ref().filter(|_| rank == 1);
            if !hint.is_some_and(|h| h.default)
                && !text.contains(hint.map_or(symbol, |h| h.original))
            {
                continue;
            }
            if collect(&file, &text, &tokenize(&text, lang), rank) {
                break;
            }
        }
    }
    let same_file = results.partition_point(|d| d.path == path);
    results[..same_file].sort_by_key(|d| d.line.abs_diff(line));
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project(files: &[(&str, &str)]) -> TempDir {
        let temp = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = temp.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        temp
    }

    fn locations(dir: &TempDir, source: &str, line: usize, symbol: &str) -> Vec<String> {
        let root = dir.path().canonicalize().unwrap();
        lookup(&root, source, line, symbol)
            .unwrap()
            .into_iter()
            .map(|d| format!("{}:{}", d.path, d.line))
            .collect()
    }

    #[test]
    fn rust_orders_real_declarations_and_ignores_comments_calls_and_build_outputs() {
        let dir = project(&[
            (
                "src/main.rs",
                "use crate::tasks::{start, stop};\nfn main() { start(); }\n",
            ),
            ("src/other.rs", "fn start() {}\n"),
            (
                "src/tasks/mod.rs",
                "/* nested /* */ fn start() {} */\npub async fn start() {}\n",
            ),
            (
                "src/calls.rs",
                "fn go<'a>() { start(); }\n// fn start() {}\nconst S: &str = r#\"fn start() {}\"#;",
            ),
            ("target/main.rs", "fn start() {}\n"),
            ("vendor/library.rs", "fn start() {}\n"),
            ("docs/start.py", "def start(): pass\n"),
        ]);
        assert_eq!(
            locations(&dir, "src/main.rs", 2, "start"),
            ["src/tasks/mod.rs:2", "src/other.rs:1"]
        );
    }

    #[test]
    fn tsx_import_alias_points_at_the_export_instead_of_the_local_call() {
        let dir = project(&[
            (
                "src/App.tsx",
                "import {\n  Button as Save\n} from './ui';\nconst App = () => <Save />;",
            ),
            (
                "src/ui/index.tsx",
                "// function Button() {}\nexport const Button = () => <button />;",
            ),
            ("node_modules/lib/index.ts", "class Save {}"),
        ]);
        assert_eq!(
            locations(&dir, "src/App.tsx", 4, "Save"),
            ["src/ui/index.tsx:2"]
        );
    }

    #[test]
    fn python_skips_docstrings_and_resolves_relative_imports() {
        let dir = project(&[
            ("pkg/view.py", "from .jobs import run as launch\nlaunch()\n"),
            (
                "pkg/jobs.py",
                "'''Example:\ndef run(): pass\n'''\nasync def run():\n    pass\n",
            ),
            ("other/jobs.py", "def run(): pass\n"),
        ]);
        assert_eq!(
            locations(&dir, "pkg/view.py", 2, "launch"),
            ["pkg/jobs.py:4"]
        );
    }

    #[test]
    fn go_finds_receivers_and_prioritizes_a_qualified_package() {
        let dir = project(&[
            (
                "main.go",
                "package main\nimport q \"example.org/lib/queue\"\nfunc main() { q.Open() }\n",
            ),
            ("client.go", "package main\nfunc (c *Client) Open() {}\n"),
            ("lib/queue/q.go", "package queue\nfunc Open() {}\n"),
        ]);
        assert_eq!(
            locations(&dir, "main.go", 3, "Open"),
            ["lib/queue/q.go:2", "client.go:2"]
        );
    }

    #[test]
    fn nearest_same_file_definition_precedes_other_candidates() {
        let dir = project(&[
            (
                "app.js",
                "class A { save() {} }\n\nclass B {\n  save() {}\n  run() { this.save(); }\n}",
            ),
            ("lib.ts", "export function save() {}"),
        ]);
        assert_eq!(
            locations(&dir, "app.js", 5, "save"),
            ["app.js:4", "app.js:1", "lib.ts:1"]
        );
    }

    #[test]
    fn rust_prefers_in_scope_bindings_over_unrelated_locals() {
        let dir = project(&[(
            "lib.rs",
            "fn run(input: usize) {\n    let x = 1;\n    { let x = 2; }\n    show(input, x);\n}",
        )]);
        assert_eq!(locations(&dir, "lib.rs", 4, "input"), ["lib.rs:1"]);
        assert_eq!(locations(&dir, "lib.rs", 4, "x"), ["lib.rs:2"]);
    }

    #[test]
    fn rejects_non_identifiers_and_bad_line_numbers() {
        let dir = project(&[("lib.rs", "fn run() {}")]);
        let root = dir.path().canonicalize().unwrap();
        for (line, symbol) in [(0, "run"), (2, "run"), (1, "run()"), (1, ""), (1, "../lib")] {
            assert_eq!(
                lookup(&root, "lib.rs", line, symbol).unwrap_err(),
                "invalid"
            );
        }
    }
}
