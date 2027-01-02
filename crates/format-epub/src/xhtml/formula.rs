//! A formula (MathML) as a line of text that can be read: limits and indices below and above, brackets,
//! fractions with a slash, a matrix by its rows, `[1, 0; 0, 1]`. Setting it in two dimensions is another
//! matter (docs/plan.md).

use roxmltree::Node;

use super::{FlowFlags, InlineSink, Parser, attr_ci, local_tag, math_child_nodes, node_text_content};
use crate::error::Result;
use crate::ir::{ComputedStyle, Inline, VerticalAlign};

/// Elements that only hold others side by side.
const ROWS: [&str; 7] = ["math", "mrow", "mstyle", "mpadded", "merror", "menclose", "mtd"];
const TOKENS: [&str; 5] = ["mi", "mn", "mo", "mtext", "ms"];
/// Between two things these have a space on either side.
const INFIX: &str = "=<>≤≥≠≈≡≅≃∼~≺≻≪≫∝∈∉∋⊂⊃⊆⊇⊊⊋→←↔⇒⇐⇔↦⟶⟹⟺+-−–±∓×·⋅∗∘⊕⊗∪∩∧∨∖⊢⊨⊥∥∣:";
/// Marks over a letter, as the characters that combine with it. Not an arrow: the fonts have none that
/// does, and it was gone.
const ACCENTS: [(&str, char); 5] = [("^ˆ\u{302}", '\u{302}'), ("~˜∼\u{303}", '\u{303}'), ("¯‾―_\u{304}\u{305}", '\u{304}'), (".˙\u{307}", '\u{307}'), ("¨\u{308}", '\u{308}')];

/// Whether the MathML says the formula, and not only its words for a screen reader, which in many books
/// are its TeX or that there are none.
pub(super) fn is_said(math: Node<'_, '_>) -> bool {
    math.descendants().any(|n| n.is_element() && TOKENS.contains(&local_tag(n).as_str()) && !node_text_content(n).trim().is_empty())
}

/// `node`, out of the elements that hold nothing but it.
fn within<'a, 'i>(mut node: Node<'a, 'i>) -> Node<'a, 'i> {
    while ROWS.contains(&local_tag(node).as_str()) {
        let kids = math_child_nodes(node);
        let [one] = kids.as_slice() else { break };
        node = *one;
    }
    node
}

/// A letter or number, with an index or a power or without: it needs no brackets in a fraction.
fn is_one(node: Node<'_, '_>) -> bool {
    let node = within(node);
    let tag = local_tag(node);
    TOKENS.contains(&tag.as_str()) || (matches!(tag.as_str(), "msup" | "msub" | "msubsup") && math_child_nodes(node).first().is_some_and(|b| is_one(*b)))
}

fn operator(node: Node<'_, '_>) -> Option<String> {
    let node = within(node);
    (local_tag(node) == "mo").then(|| node_text_content(node).trim().to_string())
}

fn is_infix(node: Node<'_, '_>) -> bool {
    operator(node).is_some_and(|o| !o.is_empty() && o.chars().all(|c| INFIX.contains(c)))
}

/// One that stands between two sides, never before one alone as a minus does.
fn is_relation(node: Node<'_, '_>) -> bool {
    is_infix(node) && !operator(node).is_some_and(|o| matches!(o.as_str(), "-" | "−" | "–" | "+" | "±" | "∓"))
}

/// The whole of its formula is `node`.
fn is_alone(node: Node<'_, '_>) -> bool {
    // Two children are enough to know: counting all of them for each of 60,000 tables in one row took 25 s.
    let holds_one = |a: Node<'_, '_>| a.children().filter(|c| c.is_element() || c.text().is_some_and(|t| c.is_text() && !t.trim().is_empty())).take(2).count() == 1;
    node.ancestors().skip(1).take_while(|a| a.is_element() && (ROWS.contains(&local_tag(*a).as_str()) || local_tag(*a) == "semantics")).all(|a| local_tag(a) == "semantics" || holds_one(a))
}

/// A sum, an integral, a limit, with what it goes from and to.
fn has_limits(node: Node<'_, '_>) -> bool {
    let node = within(node);
    match local_tag(node).as_str() {
        "munderover" | "munder" => true,
        "msubsup" | "msub" => math_child_nodes(node).first().is_some_and(|b| operator(*b).is_some_and(|o| !o.is_empty())),
        _ => false,
    }
}

/// What was collected last ends without a space.
fn close_up(sink: &mut InlineSink) {
    if let Some(Inline::Text { text, .. }) = sink.items.last_mut() {
        text.truncate(text.trim_end().len());
    }
}

impl Parser<'_> {
    /// Collects `node`, when it is an element that this reads: false leaves it to the caller.
    pub(super) fn collect_formula(&mut self, node: Node<'_, '_>, tag: &str, style: &ComputedStyle, flags: &FlowFlags, sink: &mut InlineSink) -> Result<bool> {
        let link = flags.link.as_ref();
        let kids = math_child_nodes(node);
        let kid = |n: usize| kids.get(n).copied();
        match tag {
            "mphantom" => {}
            "mspace" => {
                if attr_ci(node, "width").is_some_and(|w| w.ends_with("em") && w.starts_with(|c: char| c.is_ascii_digit() && c != '0')) {
                    self.push_text(sink, " ", style, link);
                }
            }
            // What is invisible: a product, a comma between two indices, a function being applied.
            "mo" | "mi" | "mn" => self.push_text(sink, node_text_content(node).trim().trim_matches(|c| ('\u{2061}'..='\u{2064}').contains(&c)), style, link),
            _ if ROWS.contains(&tag) => {
                // No spaces in an index: it is one thing.
                let spaced = style.vertical_align == VerticalAlign::Baseline;
                for (i, k) in kids.iter().enumerate() {
                    self.budget.tick_op()?;
                    let last = i + 1 == kids.len();
                    let between = spaced && i > 0 && !last && is_infix(*k) && !kids.get(i - 1).is_some_and(|p| is_infix(*p));
                    // `sin x`, but `sin(x)`.
                    let applied = spaced && operator(*k).as_deref() == Some("\u{2061}") && !kids.get(i + 1).is_some_and(|n| node_text_content(*n).trim_start().starts_with(['(', '[', '{']) || local_tag(*n) == "mfenced");
                    if between || applied {
                        self.push_text(sink, " ", style, link);
                    }
                    self.collect_math_node(*k, style, flags, sink)?;
                    let listed = spaced && !last && operator(*k).is_some_and(|o| matches!(o.as_str(), "," | ";"));
                    // `1/2 x` isn't 1/(2x), and a sum's upper limit isn't of what is summed.
                    let ends = spaced && !last && (local_tag(within(*k)) == "mfrac" || has_limits(*k)) && !kids.get(i + 1).is_some_and(|n| operator(*n).is_some());
                    if between || listed || ends || spaced && i == 0 && !last && is_relation(*k) {
                        self.push_text(sink, " ", style, link);
                    }
                }
                if matches!(tag, "math" | "mtd") && !kids.is_empty() {
                    close_up(sink);
                }
            }
            "msubsup" | "munderover" | "munder" | "mover" => {
                let (under, over) = match tag {
                    "munder" => (kid(1), None),
                    "mover" => (None, kid(1)),
                    _ => (kid(1), kid(2)),
                };
                let Some(base) = kid(0) else { return Ok(true) };
                let accent = over.and_then(operator).and_then(|o| ACCENTS.iter().find(|(of, _)| !o.is_empty() && o.chars().all(|c| of.contains(c))).map(|(_, c)| *c));
                let letters = Some(within(base)).filter(|b| TOKENS.contains(&local_tag(*b).as_str())).map(node_text_content);
                match (accent, letters) {
                    (Some(accent), Some(letters)) => self.push_text(sink, &letters.trim().chars().flat_map(|c| [c, accent]).collect::<String>(), style, link),
                    _ => self.collect_math_node(base, style, flags, sink)?,
                }
                // A brace under or over what it holds together says nothing in a line.
                let is_brace = |n: &Node<'_, '_>| operator(*n).is_some_and(|o| matches!(o.as_str(), "⏞" | "⏟" | "︷" | "︸" | "⎴" | "⎵"));
                if let Some(under) = under.filter(|n| !is_brace(n)) {
                    self.collect_index(under, false, style, flags, sink)?;
                }
                if let Some(over) = over.filter(|n| accent.is_none() && !is_brace(n)) {
                    self.collect_index(over, true, style, flags, sink)?;
                }
            }
            "mmultiscripts" => {
                let at = kids.iter().position(|k| local_tag(*k) == "mprescripts").unwrap_or(kids.len());
                let (base, after) = kids.split_at(1.min(at));
                let (after, before) = after.split_at(at.saturating_sub(1));
                for (i, k) in before.iter().skip(1).enumerate() {
                    self.collect_index(*k, i % 2 == 1, style, flags, sink)?;
                }
                for k in base {
                    self.collect_math_node(*k, style, flags, sink)?;
                }
                for (i, k) in after.iter().enumerate() {
                    self.collect_index(*k, i % 2 == 1, style, flags, sink)?;
                }
            }
            "mfenced" => {
                let between: Vec<char> = attr_ci(node, "separators").unwrap_or(",").chars().filter(|c| !c.is_whitespace()).collect();
                self.push_text(sink, attr_ci(node, "open").unwrap_or("("), style, link);
                for (i, k) in kids.iter().enumerate() {
                    if let Some(c) = i.checked_sub(1).and_then(|i| between.get(i).or(between.last())) {
                        self.push_text(sink, &format!("{c} "), style, link);
                    }
                    self.collect_math_node(*k, style, flags, sink)?;
                }
                self.push_text(sink, attr_ci(node, "close").unwrap_or(")"), style, link);
            }
            "mtable" => {
                let rows = kids.iter().filter(|r| matches!(local_tag(**r).as_str(), "mtr" | "mlabeledtr"));
                let rows = rows.map(|r| math_child_nodes(*r).into_iter().filter(|c| !node_text_content(*c).trim().is_empty()).collect::<Vec<_>>());
                let rows: Vec<_> = rows.filter(|cells| !cells.is_empty()).collect();
                // Equations below each other are cut at their signs, a matrix into its entries.
                let cut = rows.iter().flatten().any(|c| match math_child_nodes(*c).as_slice() {
                    [one] => is_infix(*one),
                    [first, .., last] => is_relation(*first) || is_infix(*last),
                    [] => false,
                });
                let lines = cut && is_alone(node);
                for (i, cells) in rows.iter().enumerate() {
                    if i > 0 && lines {
                        sink.items.push(Inline::Break);
                    } else if i > 0 {
                        self.push_text(sink, "; ", style, link);
                    }
                    for (j, cell) in cells.iter().enumerate() {
                        if j > 0 {
                            self.push_text(sink, if cut { " " } else { ", " }, style, link);
                        }
                        self.collect_math_node(*cell, style, flags, sink)?;
                    }
                }
            }
            "mfrac" => {
                // Without its line it is a binomial: one above the other, as a matrix of one column.
                let line = !attr_ci(node, "linethickness").is_some_and(|w| w.trim_start().starts_with('0'));
                for (i, k) in kids.iter().take(2).enumerate() {
                    if i > 0 {
                        self.push_text(sink, if line { "/" } else { "; " }, style, link);
                    }
                    let brackets = line && !is_one(*k);
                    if brackets {
                        self.push_text(sink, "(", style, link);
                    }
                    self.collect_math_node(*k, style, flags, sink)?;
                    if brackets {
                        self.push_text(sink, ")", style, link);
                    }
                }
            }
            "mroot" => {
                if let Some(index) = kid(1) {
                    self.collect_index(index, true, style, flags, sink)?;
                }
                self.push_text(sink, "√(", style, link);
                if let Some(of) = kid(0) {
                    self.collect_math_node(of, style, flags, sink)?;
                }
                self.push_text(sink, ")", style, link);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Something small below or above the line, as the caller has an index and a power.
    fn collect_index(&mut self, node: Node<'_, '_>, up: bool, style: &ComputedStyle, flags: &FlowFlags, sink: &mut InlineSink) -> Result<()> {
        let mut small = style.clone();
        small.font_size_pt = (style.font_size_pt * 0.72).clamp(4.0, 96.0);
        small.vertical_align = if up { VerticalAlign::Super } else { VerticalAlign::Sub };
        self.collect_math_node_with_style(node, &small, flags, sink)
    }
}
