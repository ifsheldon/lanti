//! Zotero's notes, which are HTML its note editor writes, as Markdown (spec 7.4): headings,
//! lists, tables, quotes, code, links, bold, italic, strike-through, formulas as `$…$`, embedded
//! pictures as links to their files, citations with the cited items' keys. Colours are dropped;
//! underlines, superscripts and subscripts stay HTML tags, which Markdown allows.
//!
//! The HTML is the editor's own (ProseMirror's, or TinyMCE's in old notes), so this reads a small
//! language and is forgiving: an unknown tag gives its contents, a stray close tag nothing.
//! A note may also be someone else's: whatever is in it, reading takes time in line with its
//! length, so nothing here looks through the rest of the note more than once in vain.

/// Deeper than any note a person writes; past it a tag is passed over and its contents stay, so
/// that a hostile note can't exhaust the stack.
const MAX_DEPTH: usize = 100;

const VOID: &[&str] = &["br", "img", "hr", "col", "input", "meta", "link", "wbr"];
const BLOCK: &[&str] = &["p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "pre", "table", "thead", "tbody", "tfoot", "tr", "hr", "body", "html", "section", "article"];

#[derive(Debug, Default)]
struct Element {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}

#[derive(Debug)]
enum Node {
    Text(String),
    Element(Element),
}

impl Element {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    fn class(&self, name: &str) -> bool {
        self.attr("class").is_some_and(|c| c.split_whitespace().any(|x| x == name))
    }
}

/// HTML's character references: the numeric ones and the names the editor and old notes use.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        // The longest name read has 8 characters.
        let known = after.bytes().take(11).position(|b| b == b';').and_then(|i| Some((after.get(..i)?, after.get(i + 1..)?))).and_then(|(name, next)| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                "ndash" => '–',
                "mdash" => '—',
                "hellip" => '…',
                "lsquo" => '‘',
                "rsquo" => '’',
                "ldquo" => '“',
                "rdquo" => '”',
                "copy" => '©',
                "times" => '×',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, next))
        });
        match known {
            Some((c, next)) => {
                out.push(c);
                rest = next;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What's between `<` and its `>`, quotes respected, and what follows.
fn tag_end(s: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '>') => return Some((s.get(..i)?, s.get(i + 1..)?)),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
    }
    None
}

fn attributes(mut s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    loop {
        s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if s.is_empty() {
            return out;
        }
        let end = s.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(s.len());
        let (name, after) = s.split_at_checked(end).unwrap_or((s, ""));
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('=').map(str::trim_start) {
            None => ("", after),
            Some(v) => match v.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let inner = v.strip_prefix(q).unwrap_or(v);
                    inner.split_once(q).unwrap_or((inner, ""))
                }
                _ => v.split_once(char::is_whitespace).unwrap_or((v, "")),
            },
        };
        if name.is_empty() {
            // `="x"` with no name: passed over, and `s` still gets shorter.
            s = s.strip_prefix('=').unwrap_or("");
            continue;
        }
        out.push((name.to_ascii_lowercase(), unescape(value)));
        s = next;
    }
}

fn parse(html: &str) -> Vec<Node> {
    let mut open: Vec<Element> = vec![Element::default()];
    fn add(open: &mut [Element], n: Node) {
        if let Some(e) = open.last_mut() {
            e.children.push(n);
        }
    }
    fn close_to(open: &mut Vec<Element>, len: usize) {
        while open.len() > len.max(1) {
            if let Some(e) = open.pop() {
                add(open, Node::Element(e));
            }
        }
    }
    let mut rest = html;
    // Until a quote in a tag is found not to end: then none is trusted to hold a `>`.
    let mut quotes = true;
    // No `>` is left: neither is a tag.
    let mut tags = true;
    while !rest.is_empty() {
        let Some((text, after)) = rest.split_once('<').filter(|_| tags) else {
            add(&mut open, Node::Text(unescape(rest)));
            break;
        };
        if !text.is_empty() {
            add(&mut open, Node::Text(unescape(text)));
        }
        if let Some(c) = after.strip_prefix("!--") {
            rest = c.split_once("-->").map_or("", |(_, n)| n);
            continue;
        }
        // A `<` that starts no tag is a character of the text.
        let starts = after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?');
        let mut end = if starts && quotes { tag_end(after) } else { None };
        if starts && end.is_none() {
            quotes = false;
            end = after.split_once('>');
            tags = end.is_some();
        }
        let Some((inside, next)) = end else {
            add(&mut open, Node::Text("<".to_string()));
            rest = after;
            continue;
        };
        rest = next;
        if let Some(name) = inside.strip_prefix('/') {
            let name = name.trim().to_ascii_lowercase();
            if let Some(i) = open.iter().skip(1).rposition(|e| e.tag == name) {
                close_to(&mut open, i + 1);
            }
            continue;
        }
        if inside.starts_with(['!', '?']) {
            continue;
        }
        let end = inside.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(inside.len());
        let (name, attrs) = inside.split_at_checked(end).unwrap_or((inside, ""));
        let tag = name.to_ascii_lowercase();
        // A script's or a style's text isn't the note's.
        if tag == "script" || tag == "style" {
            let close = format!("</{tag}");
            rest = rest.match_indices("</").filter_map(|(i, _)| rest.get(i..)).find(|r| r.get(..close.len()).is_some_and(|c| c.eq_ignore_ascii_case(&close))).unwrap_or("");
            continue;
        }
        // What HTML closes by itself: a paragraph at the next block, a list item or a table's
        // cell and row at the next one.
        let ends: &[&str] = match tag.as_str() {
            "li" => &["li"],
            "td" | "th" => &["td", "th"],
            "tr" => &["td", "th", "tr"],
            t if BLOCK.contains(&t) => &["p"],
            _ => &[],
        };
        let stop: &[&str] = if tag == "li" { &["ul", "ol"] } else { &["table", "li", "blockquote", "td", "th"] };
        if let Some(i) = open.iter().skip(1).rposition(|e| ends.contains(&e.tag.as_str()))
            && !open.iter().skip(i + 2).any(|e| stop.contains(&e.tag.as_str()))
        {
            close_to(&mut open, i + 1);
        }
        let e = Element { attrs: attributes(attrs), tag, children: Vec::new() };
        if VOID.contains(&e.tag.as_str()) {
            add(&mut open, Node::Element(e));
        } else if open.len() < MAX_DEPTH {
            open.push(e);
        }
    }
    close_to(&mut open, 1);
    open.pop().map_or_default(|e| e.children)
}

/// What a note names that only the importer knows.
pub trait Names {
    /// The file an embedded picture (its attachment's key) was copied to, relative to the note.
    fn image(&self, key: &str) -> Option<String>;
    /// The citation key of the item with this Zotero URI.
    fn cited(&self, uri: &str) -> Option<String>;
}

struct Writer<'a> {
    names: &'a dyn Names,
}

/// Text as Markdown shows it unchanged: the characters that would start a mark escaped, an
/// underscore only beside a non-letter (`snake_case` stays).
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev = ' ';
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        let next = it.peek().copied().unwrap_or(' ');
        let mark = match c {
            '\\' | '*' | '`' | '[' | ']' => true,
            '_' => !(prev.is_alphanumeric() && next.is_alphanumeric()),
            '<' => next.is_ascii_alphabetic() || matches!(next, '/' | '!'),
            '~' => next == '~' || prev == '~',
            _ => false,
        };
        if mark {
            out.push('\\');
        }
        out.push(c);
        prev = c;
    }
    out
}

/// A paragraph's first characters that would make it a heading, a list or a quote, escaped.
fn escape_start(s: String) -> String {
    let digits = s.trim_start_matches(|c: char| c.is_ascii_digit());
    if digits.len() < s.len() && digits.starts_with(['.', ')']) && digits.chars().nth(1).is_none_or(|c| c == ' ') {
        let n = s.len() - digits.len();
        let (a, b) = s.split_at_checked(n).unwrap_or((s.as_str(), ""));
        return format!("{a}\\{b}");
    }
    let marks = s.starts_with(['#', '>']) || (s.starts_with(['-', '+']) && s.chars().nth(1).is_none_or(|c| c == ' ' || c == '-'));
    if marks { format!("\\{s}") } else { s }
}

/// `inner` between two marks, the white space at its ends outside them (`** a**` is no bold).
fn wrap(inner: &str, mark: &str) -> String {
    let t = inner.trim();
    if t.is_empty() {
        return inner.to_string();
    }
    let lead = if inner.starts_with(char::is_whitespace) { " " } else { "" };
    let tail = if inner.ends_with(char::is_whitespace) { " " } else { "" };
    format!("{lead}{mark}{t}{mark}{tail}")
}

/// The longest run of backticks in `s`: a code mark must be longer.
fn backticks(s: &str) -> usize {
    s.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// A link's target: in `<…>` when it holds what would end it.
fn target(url: &str) -> String {
    let url = url.replace(['\n', '\r'], "");
    if url.contains([' ', '(', ')', '<', '>']) { format!("<{}>", url.replace('<', "%3C").replace('>', "%3E")) } else { url }
}

fn text_of(nodes: &[Node], out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Element(e) if e.tag == "br" => out.push('\n'),
            Node::Element(e) => text_of(&e.children, out),
        }
    }
}

fn indent(s: &str, first: &str, rest: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for (i, line) in s.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let lead = if i == 0 { first } else { rest };
        out.push_str(if line.is_empty() { lead.trim_end() } else { lead });
        out.push_str(line);
    }
    out
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        let mut ahead = it.clone();
        let hex = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16)).and_then(|d| u8::try_from(d).ok());
        match (b == b'%').then(|| Some(hex(ahead.next())? * 16 + hex(ahead.next())?)).flatten() {
            Some(v) => {
                out.push(v);
                it = ahead;
            }
            None => out.push(b),
        }
    }
    String::from_utf8_lossy_owned(out)
}

impl Writer<'_> {
    fn inline(&self, nodes: &[Node]) -> String {
        let mut out = String::new();
        for n in nodes {
            match n {
                Node::Text(t) => {
                    // White space runs are one space, as a browser shows them.
                    let mut s = String::with_capacity(t.len());
                    for c in t.chars() {
                        let c = if c.is_whitespace() { ' ' } else { c };
                        if c != ' ' || !s.ends_with(' ') {
                            s.push(c);
                        }
                    }
                    let s = if out.ends_with([' ', '\n']) || out.is_empty() { s.trim_start_matches(' ') } else { s.as_str() };
                    out.push_str(&escape(s));
                }
                Node::Element(e) => out.push_str(&self.inline_element(e)),
            }
        }
        out
    }

    fn inline_element(&self, e: &Element) -> String {
        if e.class("math") {
            let mut t = String::new();
            text_of(&e.children, &mut t);
            let t = t.trim().trim_matches('$').trim().to_string();
            return if t.is_empty() { t } else { format!("${t}$") };
        }
        match e.tag.as_str() {
            "br" => return "\\\n".to_string(),
            "img" => return self.image(e),
            "code" => {
                let mut t = String::new();
                text_of(&e.children, &mut t);
                let ticks = "`".repeat(backticks(&t) + 1);
                let pad = if t.starts_with('`') || t.ends_with('`') { " " } else { "" };
                return if t.is_empty() { t } else { format!("{ticks}{pad}{t}{pad}{ticks}") };
            }
            _ => {}
        }
        let inner = self.inline(&e.children);
        let style = e.attr("style").unwrap_or("");
        match e.tag.as_str() {
            "strong" | "b" => wrap(&inner, "**"),
            "em" | "i" => wrap(&inner, "*"),
            "s" | "del" | "strike" => wrap(&inner, "~~"),
            "span" if style.contains("line-through") => wrap(&inner, "~~"),
            t @ ("u" | "sub" | "sup") if !inner.trim().is_empty() => format!("<{t}>{inner}</{t}>"),
            "a" => match e.attr("href").filter(|h| !h.trim().is_empty()) {
                Some(h) if inner.trim().is_empty() => format!("[{}]({})", escape(h), target(h)),
                Some(h) => format!("[{}]({})", inner.trim(), target(h)),
                None => inner,
            },
            "span" if e.class("citation") => format!("{inner}{}", self.citation(e.attr("data-citation").unwrap_or(""))),
            // A table's row or a list met where only text goes: its words, apart.
            t if BLOCK.contains(&t) => format!("{inner} "),
            _ => inner,
        }
    }

    /// The keys of the items a citation names, as Pandoc writes them (` [@smith2020deep]`);
    /// nothing when none of them came in.
    fn citation(&self, data: &str) -> String {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&percent_decode(data)) else { return String::new() };
        let mut keys: Vec<String> = Vec::new();
        for item in v.get("citationItems").and_then(|i| i.as_array()).into_iter().flatten() {
            let uris = item.get("uris").and_then(|u| u.as_array()).into_iter().flatten().filter_map(|u| u.as_str());
            if let Some(k) = uris.filter_map(|u| self.names.cited(u)).next() {
                keys.push(format!("@{k}"));
            }
        }
        if keys.is_empty() { String::new() } else { format!(" [{}]", keys.join("; ")) }
    }

    fn image(&self, e: &Element) -> String {
        let alt = escape(e.attr("alt").unwrap_or(""));
        let src = e.attr("data-attachment-key").and_then(|k| self.names.image(k)).or_else(|| e.attr("src").map(str::to_string));
        src.map_or_default(|s| format!("![{alt}]({})", target(&s)))
    }

    /// A paragraph's text: its line ends trimmed, no line break at its end.
    fn paragraph(&self, nodes: &[Node]) -> String {
        let s = self.inline(nodes);
        let mut s = s.trim();
        while let Some(t) = s.strip_suffix("\\\n").or_else(|| s.strip_suffix('\\').filter(|t| !t.ends_with('\\'))) {
            s = t.trim_end();
        }
        let lines: Vec<&str> = s.lines().map(str::trim).collect();
        escape_start(lines.join("\n"))
    }

    fn blocks(&self, nodes: &[Node], out: &mut Vec<String>) {
        // Text and inline marks between blocks are a paragraph of their own.
        let mut start = 0;
        for (i, n) in nodes.iter().enumerate() {
            let Node::Element(e) = n else { continue };
            if !BLOCK.contains(&e.tag.as_str()) {
                continue;
            }
            self.loose(nodes.get(start..i).unwrap_or_default(), out);
            start = i + 1;
            self.block(e, out);
        }
        self.loose(nodes.get(start..).unwrap_or_default(), out);
    }

    fn loose(&self, nodes: &[Node], out: &mut Vec<String>) {
        let p = self.paragraph(nodes);
        if !p.is_empty() {
            out.push(p);
        }
    }

    fn block(&self, e: &Element, out: &mut Vec<String>) {
        let has_blocks = |e: &Element| e.children.iter().any(|n| matches!(n, Node::Element(c) if BLOCK.contains(&c.tag.as_str())));
        match e.tag.as_str() {
            "hr" => out.push("---".to_string()),
            "pre" => {
                let mut t = String::new();
                text_of(&e.children, &mut t);
                if e.class("math") {
                    let t = t.trim().trim_matches('$').trim().to_string();
                    if !t.is_empty() {
                        out.push(format!("$$\n{t}\n$$"));
                    }
                } else {
                    let fence = "`".repeat(backticks(&t).max(2) + 1);
                    out.push(format!("{fence}\n{}\n{fence}", t.trim_matches('\n')));
                }
            }
            "ul" | "ol" => {
                let list = self.list(e);
                if !list.is_empty() {
                    out.push(list);
                }
            }
            "blockquote" => {
                let mut inner = Vec::new();
                self.blocks(&e.children, &mut inner);
                if !inner.is_empty() {
                    out.push(indent(&inner.join("\n\n"), "> ", "> "));
                }
            }
            "table" => {
                let t = self.table(e);
                if !t.is_empty() {
                    out.push(t);
                }
            }
            h if !has_blocks(e) && h.strip_prefix('h').is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6")) => {
                let n = h.strip_prefix('h').and_then(|n| n.parse().ok()).unwrap_or(1);
                let t = self.inline(&e.children).replace("\\\n", " ");
                if !t.trim().is_empty() {
                    out.push(format!("{} {}", "#".repeat(n), t.trim()));
                }
            }
            _ => self.blocks(&e.children, out),
        }
    }

    fn list(&self, e: &Element) -> String {
        let ordered = e.tag == "ol";
        let mut n: u64 = e.attr("start").and_then(|s| s.parse().ok()).unwrap_or(1);
        let mut out: Vec<String> = Vec::new();
        for c in &e.children {
            let Node::Element(c) = c else { continue };
            // A list straight inside a list (old notes): under the item before it.
            if matches!(c.tag.as_str(), "ul" | "ol") {
                out.push(indent(&self.list(c), "  ", "  "));
                continue;
            }
            let mut inner = Vec::new();
            self.blocks(&c.children, &mut inner);
            let mark = if ordered { format!("{n}. ") } else { "- ".to_string() };
            n = n.saturating_add(1);
            // A nested list goes right under its item's line; paragraphs keep their blank line.
            let mut body = String::new();
            for (i, b) in inner.iter().enumerate() {
                if i > 0 {
                    let nested = b.starts_with("- ") || b.starts_with(|c: char| c.is_ascii_digit());
                    body.push_str(if nested { "\n" } else { "\n\n" });
                }
                body.push_str(b);
            }
            out.push(if body.is_empty() { mark.trim_end().to_string() } else { indent(&body, &mark, &" ".repeat(mark.len())) });
        }
        out.join("\n")
    }

    fn table(&self, e: &Element) -> String {
        fn rows<'e>(e: &'e Element, out: &mut Vec<&'e Element>) {
            for c in &e.children {
                if let Node::Element(c) = c {
                    if c.tag == "tr" { out.push(c) } else { rows(c, out) }
                }
            }
        }
        let mut trs = Vec::new();
        rows(e, &mut trs);
        let cells: Vec<Vec<String>> = trs
            .iter()
            .map(|r| {
                let cell = |c: &Element| {
                    let mut parts = Vec::new();
                    self.blocks(&c.children, &mut parts);
                    parts.join("<br>").replace("\\\n", "<br>").replace('\n', "<br>").replace('|', "\\|")
                };
                r.children.iter().filter_map(|c| if let Node::Element(c) = c { matches!(c.tag.as_str(), "td" | "th").then(|| cell(c)) } else { None }).collect()
            })
            .collect();
        let width = cells.iter().map(Vec::len).max().unwrap_or(0);
        if width == 0 {
            return String::new();
        }
        let line = |r: &[String]| {
            let mut s = String::from("|");
            for i in 0..width.min(MAX_FILL).max(r.len()) {
                s.push(' ');
                s.push_str(r.get(i).map_or("", String::as_str));
                s.push_str(" |");
            }
            s
        };
        let mut out = Vec::new();
        for (i, r) in cells.iter().enumerate() {
            out.push(line(r));
            // Markdown's tables have a header row: the first, as Zotero's own export does.
            if i == 0 {
                out.push(format!("|{}", " --- |".repeat(width)));
            }
        }
        out.join("\n")
    }
}

/// The most columns a table's short rows are filled up to: one row of very many cells must not
/// make every other as long.
const MAX_FILL: usize = 200;

/// A note's HTML as Markdown, ending in a line break; empty for a note with nothing in it.
pub fn to_markdown(html: &str, names: &dyn Names) -> String {
    let w = Writer { names };
    let mut out = Vec::new();
    // A note of plain text (an import's, a plugin's) keeps its lines.
    if !html.contains('<') {
        let t = unescape(html);
        return if t.trim().is_empty() { String::new() } else { format!("{}\n", t.trim_end()) };
    }
    w.blocks(&parse(html), &mut out);
    if out.is_empty() { String::new() } else { format!("{}\n", out.join("\n\n")) }
}

/// The words of a field Zotero keeps with a little HTML in it (an annotation's comment: `<b>`,
/// `<i>`, `<sub>`, `<sup>`): the tags gone, the line breaks kept.
pub fn plain(s: &str) -> String {
    if !s.contains(['<', '&']) {
        return s.trim().to_string();
    }
    let mut out = String::new();
    text_of(&parse(s), &mut out);
    out.trim().to_string()
}
