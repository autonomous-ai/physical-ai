//! Every string literal of lamp-update's own source (tests, and the
//! refusal names' table of texts others wrote, left out), with
//! the line it starts on, cut at its `{…}` holes: what `site::of` matches a
//! refusal's text against, to say the line that wrote it (`at=` in
//! `update/status`) and nothing of the text itself.
use std::{env, fs, path::Path};

/// One literal: its file, as `file!()` names it, its line, the fixed parts
/// between its holes, and whether it begins or ends with a hole.
struct Literal {
    file: String,
    line: u32,
    parts: Vec<String>,
    opens: bool,
    closes: bool,
}

fn walk(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                walk(&path, found);
            }
        } else if name.ends_with(".rs")
            && name != "tests.rs"
            && !name.ends_with("_tests.rs")
            // It names texts others wrote; it writes none of them.
            && name != "refusal.rs"
            && name != "site.rs"
        {
            found.push(path);
        }
    }
}

/// The source before its first `#[cfg(test)]` module.
fn before_tests(source: &str) -> &str {
    let mut at = 0;
    let mut lines = source.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|next| next.trim_start().starts_with("mod "))
        {
            return &source[..at];
        }
        at += line.len();
    }
    source
}

/// The string literals of `source`, decoded, with their first lines, less
/// those that only read a text ([`reads`]).
fn literals(source: &str) -> Vec<(u32, String)> {
    let bytes: Vec<char> = source.chars().collect();
    let mut found = Vec::new();
    let mut line = 1u32;
    let mut i = 0;
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    while i < bytes.len() {
        let c = bytes[i];
        let before = if i == 0 { ' ' } else { bytes[i - 1] };
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && bytes.get(i + 1) == Some(&'/') {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && bytes.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == '*' && bytes[i + 1] == '/') {
                if bytes[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
        } else if c == '\'' {
            // A char ('"', '\'', '\\', '\u{..}') or a lifetime.
            if bytes.get(i + 1) == Some(&'\\') {
                let mut j = i + 2;
                while j < bytes.len() && j < i + 12 && bytes[j] != '\'' {
                    j += 1;
                }
                i = j + 1;
            } else if bytes.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if c == 'r' && !ident(before) && matches!(bytes.get(i + 1), Some('"' | '#')) {
            let mut j = i + 1;
            let mut hashes = 0;
            while bytes.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if bytes.get(j) != Some(&'"') {
                i += 1;
                continue;
            }
            let start = line;
            j += 1;
            let mut text = String::new();
            while j < bytes.len() {
                if bytes[j] == '"' && (1..=hashes).all(|k| bytes.get(j + k) == Some(&'#')) {
                    break;
                }
                if bytes[j] == '\n' {
                    line += 1;
                }
                text.push(bytes[j]);
                j += 1;
            }
            if !reads(&bytes, i, j + 1 + hashes) {
                found.push((start, text));
            }
            i = j + 1 + hashes;
        } else if c == '"' {
            let start = line;
            let mut j = i + 1;
            let mut text = String::new();
            while j < bytes.len() && bytes[j] != '"' {
                if bytes[j] == '\\' {
                    j += 1;
                    match bytes.get(j) {
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('r') => text.push('\r'),
                        Some('0') => text.push('\0'),
                        Some('\n') => {
                            line += 1;
                            while bytes.get(j + 1).is_some_and(|c| c.is_whitespace()) {
                                j += 1;
                                if bytes[j] == '\n' {
                                    line += 1;
                                }
                            }
                        }
                        Some('x') => {
                            let hex: String =
                                bytes[j + 1..(j + 3).min(bytes.len())].iter().collect();
                            if let Ok(code) = u8::from_str_radix(&hex, 16) {
                                text.push(char::from(code));
                            }
                            j += 2;
                        }
                        Some('u') => {
                            let mut k = j + 2;
                            let mut hex = String::new();
                            while k < bytes.len() && bytes[k] != '}' {
                                hex.push(bytes[k]);
                                k += 1;
                            }
                            if let Some(code) =
                                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                            {
                                text.push(code);
                            }
                            j = k;
                        }
                        Some(other) => text.push(*other),
                        None => {}
                    }
                } else {
                    if bytes[j] == '\n' {
                        line += 1;
                    }
                    text.push(bytes[j]);
                }
                j += 1;
            }
            if !reads(&bytes, i, j + 1) {
                found.push((start, text));
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    found
}

/// Whether the literal at `chars[start..end]` only reads a text another
/// wrote, as systemd's or the kernel's words: what is looked for in it
/// (`contains`, `strip_prefix`, `strip_suffix`, `starts_with`,
/// `ends_with`, `find`, `rfind`, `split_once`, `rsplit_once`, `replace`'s
/// first, also through a `format!` there), what it is compared to (`==`, `!=`), or a pattern
/// (a `match` arm, `matches!`). Such a line never wrote the text, so it is
/// never said as where a refusal came from.
fn reads(chars: &[char], start: usize, end: usize) -> bool {
    // Its own line and the one before it (a call's arguments may start on
    // the next line), and its own line and the one after it.
    let newline = |&at: &usize| chars[at] == '\n';
    let from = (0..start)
        .rev()
        .filter(newline)
        .nth(1)
        .map_or(0, |at| at + 1);
    let to = (end..chars.len())
        .filter(newline)
        .nth(1)
        .unwrap_or(chars.len());
    let before: String = chars[from..start].iter().collect();
    let mut before = before.trim_end();
    // `format!(` and `&` between the call and the literal.
    loop {
        let trimmed = before
            .strip_suffix('&')
            .or_else(|| before.strip_suffix("format!("))
            .map(str::trim_end);
        match trimmed {
            Some(rest) => before = rest,
            None => break,
        }
    }
    let called = [
        ".contains(",
        ".strip_prefix(",
        ".strip_suffix(",
        ".starts_with(",
        ".ends_with(",
        ".find(",
        ".rfind(",
        ".split_once(",
        ".rsplit_once(",
        ".replace(",
    ];
    // Compared inside a value made for it: `== Some("…")`, `!= Keep("…")`.
    let made = before
        .strip_suffix('(')
        .map(|rest| rest.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == ':'))
        .map(str::trim_end);
    if called.iter().any(|call| before.ends_with(call))
        || before.ends_with("==")
        || before.ends_with("!=")
        || made.is_some_and(|rest| rest.ends_with("==") || rest.ends_with("!="))
        || before.ends_with("matches!(")
    {
        return true;
    }
    // A pattern among others, or `matches!(x, "…")`.
    // Not a closure's `|why| "…"`: the alternative after another pattern.
    let alternative = before
        .strip_suffix('|')
        .filter(|rest| !rest.ends_with('|'))
        .map(str::trim_end)
        .is_some_and(|rest| rest.ends_with('"') || rest.ends_with(')'));
    if alternative
        || before.rsplit_once("matches!(").is_some_and(|(_, inside)| {
            !inside.contains(')') && !inside.contains(';') && inside.contains(',')
        })
    {
        return true;
    }
    let after: String = chars[end.min(to)..to].iter().collect();
    let after = after.trim_start();
    // Compared, or the pattern of an arm: `"…" =>`, `"…" |`, `Some("…") =>`.
    // Also a tuple's first: `Some(("…", _)) =>`.
    let mut after = after.trim_start_matches(|c: char| c == ')' || c.is_whitespace());
    while let Some(rest) = after.strip_prefix(", _") {
        after = rest.trim_start_matches(|c: char| c == ')' || c.is_whitespace());
    }
    after.starts_with("==")
        || after.starts_with("!=")
        || after.starts_with("=>")
        || (after.starts_with('|') && !after.starts_with("||"))
}

/// The name of the `const` whose value is the literal on `line`, if it is
/// one: on that line, or the one before it.
fn const_of<'a>(lines: &[&'a str], line: u32) -> Option<&'a str> {
    let at = usize::try_from(line).ok()?.checked_sub(1)?;
    [Some(at), at.checked_sub(1)]
        .into_iter()
        .flatten()
        .filter_map(|at| lines.get(at))
        .find_map(|line| {
            let rest = line.split_once("const ")?.1;
            let name = rest.split_once(':')?.0.trim();
            (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
                .then_some(name)
        })
}

/// Whether every use of the `const` `name` only reads a text ([`reads`]):
/// at least one use, none that says it (`{name}` in a text, `.into()`,
/// returned …). Its length alone is no use.
fn only_read(name: &str, sources: &[(std::path::PathBuf, String)], codes: &[Vec<char>]) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut used = false;
    for ((_, source), code) in sources.iter().zip(codes) {
        for (at, _) in source.match_indices(name) {
            let end_at = at + name.len();
            if source[..at].chars().next_back().is_some_and(ident)
                || source[end_at..].chars().next().is_some_and(ident)
            {
                continue;
            }
            let line = &source[source[..at].rfind('\n').map_or(0, |line| line + 1)..at];
            if line.trim_start().starts_with("//")
                || line.trim_end().ends_with("const")
                || source[end_at..].starts_with(".len()")
            {
                continue;
            }
            let end = source[..end_at].chars().count();
            let mut start = end - name.chars().count();
            while start > 0 && (ident(code[start - 1]) || code[start - 1] == ':') {
                start -= 1;
            }
            if !reads(code, start, end) {
                return false;
            }
            used = true;
        }
    }
    used
}

/// `text` cut at its `{…}` holes, `{{` and `}}` as braces.
fn cut(text: &str) -> (Vec<String>, bool, bool) {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = vec![String::new()];
    let mut opens = false;
    let mut closes = false;
    let mut i = 0;
    while i < chars.len() {
        match (chars[i], chars.get(i + 1)) {
            ('{', Some('{')) | ('}', Some('}')) => {
                parts.last_mut().unwrap().push(chars[i]);
                i += 2;
            }
            ('{', _) => {
                if i == 0 {
                    opens = true;
                }
                while i < chars.len() && chars[i] != '}' {
                    i += 1;
                }
                i += 1;
                if i >= chars.len() {
                    closes = true;
                }
                parts.push(String::new());
            }
            (c, _) => {
                parts.last_mut().unwrap().push(c);
                i += 1;
            }
        }
    }
    parts.retain(|part| !part.is_empty());
    (parts, opens, closes)
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let src = Path::new(&manifest).join("src");
    println!("cargo::rerun-if-changed={}", src.display());
    let mut files = Vec::new();
    walk(&src, &mut files);
    files.sort();
    let sources: Vec<(std::path::PathBuf, String)> = files
        .into_iter()
        .filter_map(|path| {
            let source = fs::read_to_string(&path).ok()?;
            Some((path, before_tests(&source).to_owned()))
        })
        .collect();
    let codes: Vec<Vec<char>> = sources
        .iter()
        .map(|(_, source)| source.chars().collect())
        .collect();
    let mut all = Vec::new();
    for (path, source) in &sources {
        let relative = path
            .strip_prefix(&manifest)
            .expect("under the crate")
            .to_string_lossy()
            .replace('\\', "/");
        let lines: Vec<&str> = source.lines().collect();
        for (line, text) in literals(source) {
            if const_of(&lines, line).is_some_and(|name| only_read(name, &sources, &codes)) {
                continue;
            }
            let (parts, opens, closes) = cut(&text);
            // Words, as a refusal is: a fixed part with a space inside it,
            // not a name, a path or a key, which a refusal may carry as its
            // value. Of those that match, the innermost then the longest
            // wins (`src/site.rs`).
            if parts.iter().any(|part| part.trim().contains(' ')) {
                all.push(Literal {
                    file: format!("crates/update/{relative}"),
                    line,
                    parts,
                    opens,
                    closes,
                });
            }
        }
    }
    let mut said = String::from(
        "/// lamp-update's own string literals (`build.rs`): file, line, fixed\n\
         /// parts, opens with a hole, closes with one.\n\
         pub(crate) static LITERALS: &[(&str, u32, &[&str], bool, bool)] = &[\n",
    );
    for literal in &all {
        said.push_str(&format!(
            "    ({:?}, {}, &{:?}, {}, {}),\n",
            literal.file, literal.line, literal.parts, literal.opens, literal.closes
        ));
    }
    said.push_str("];\n");
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out).join("literals.rs"), said).expect("literals.rs written");
}
