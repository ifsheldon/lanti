//! METS (`<mets xmlns="http://www.loc.gov/METS/">`): digital library objects (Goobi,
//! Kitodo, the Library of Congress, DSpace) whose descriptive metadata sections hold MODS
//! records, and whose file section lists the object's files.
//!
//! A port of Zotero's "METS" import translator (`METS.js`), Copyright © 2021 Abe Jellinek.
//! Licensed under the GNU Affero General Public License, version 3 or later. Each MODS section
//! is read by [`crate::mods`]; a MARC section by [`crate::marcxml`], else [`crate::marc`] (the
//! translator tries MAB2 too); `OTHER` sections are skipped, as in the translator, and any other
//! type is an error for that section (the translator stops the whole file). The object's files are
//! links on every item, as URLs: nothing is fetched.

use crate::item::{Attachment, Item};
use crate::xml::{self, N};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "mets", name: "METS", extensions: &["xml", "mets"], detect, reader: Reader::Xml { record: &["mods", "record"], read } };

const NS: &str = "http://www.loc.gov/METS/";

/// `detectImport`: `<mets` on one of the first lines with something on them (it gives up after
/// the ninth). The root `mets` in METS's namespace is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    match xml::root(text) {
        Some(r) if r.name == "mets" && r.namespace == Some(NS) => 95,
        _ if text.split('\n').filter(|l| !l.is_empty()).take(9).any(|l| l.contains("<mets")) => 60,
        _ => 0,
    }
}

/// `createAttachments`: the object's files with a URL, as links; none when there are more than
/// five (the translator takes that for something wrong).
fn attachments(mets: N) -> Vec<Attachment> {
    let mut out = Vec::new();
    for file in xml::descendants(mets, "fileSec").flat_map(|s| xml::descendants(s, "file")) {
        if out.len() >= 5 {
            return Vec::new();
        }
        let mime = file.attribute("MIMETYPE").filter(|m| !m.is_empty());
        let url = xml::descendants(file, "FLocat").find(|l| l.attribute("LOCTYPE") == Some("URL")).and_then(|l| xml::attr(l, "href")).filter(|u| !u.is_empty());
        if let (Some(mime), Some(url)) = (mime, url) {
            let title = if mime == "application/pdf" {
                "PDF"
            } else if mime.starts_with("audio/") {
                "Audio"
            } else if mime.starts_with("video/") {
                "Video"
            } else if mime.starts_with("image/") {
                "Image"
            } else {
                "Attachment"
            };
            out.push(Attachment { title: title.into(), path: url.into(), mime_type: Some(mime.into()) });
        }
    }
    out
}

/// `atob`: standard base64, white space ignored. `None` when it isn't base64.
fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
    }
    Some(out)
}

/// `callImport`'s handler: an item with fewer than two fields is dropped, `zxx` (no linguistic
/// content) isn't a language, and the object's files are added. Those dropped aren't records that
/// can't be read: they are the headings of a scanned book's chapters, dozens in one file.
fn finish(mut item: Item, files: &[Attachment]) -> Option<Item> {
    if item.fields().count() <= 1 {
        return None;
    }
    item.attachments.extend_from_slice(files);
    if item.get("language") == Some("zxx") {
        item.set("language", None::<String>);
    }
    Some(item)
}

/// The MODS records of a metadata section's content, `scope` being the section (the record's
/// document, for MODS's searches of the whole document).
fn mods_items(content: N, scope: N, files: &[Attachment], out: &mut Vec<Result<Item, String>>) {
    for root in xml::elements(content) {
        for m in crate::mods::records(root) {
            // The translator empties a MODS record's call number.
            out.extend(finish(crate::mods::item(m, scope), files).map(|mut i| {
                i.set("callNumber", None::<String>);
                Ok(i)
            }));
        }
    }
}

/// One `dmdSec`.
fn section(dmd: N, files: &[Attachment], out: &mut Vec<Result<Item, String>>) {
    // The translator throws on a section without `mdWrap` (metadata kept in another file).
    let Some(wrap) = xml::descendants(dmd, "mdWrap").next() else { return };
    let kind = wrap.attribute("MDTYPE").unwrap_or_default();
    match kind {
        "MODS" => {
            let data = xml::elements(wrap).find(|c| matches!(c.tag_name().name(), "xmlData" | "binData"));
            match data {
                Some(d) if d.tag_name().name() == "binData" => {
                    let decoded = base64(&xml::text(d)).and_then(|b| String::from_utf8(b).ok());
                    let Some(text) = decoded else {
                        out.push(Err("a MODS section's base64 data can't be read".into()));
                        return;
                    };
                    match xml::parse_file(&text) {
                        Ok(doc) => mods_items(doc.root(), doc.root(), files, out),
                        Err(e) => out.push(Err(format!("a MODS section: {e}"))),
                    }
                }
                Some(d) => mods_items(d, d, files, out),
                None => mods_items(wrap, wrap, files, out),
            }
        }
        // The section doesn't say which MARC it holds, so the translator tries MARCXML, then
        // binary MARC (and MAB2 after them, which isn't tried here: no METS file with it is known).
        "MARC" => {
            let finished = |items: Vec<Result<Item, String>>, out: &mut Vec<Result<Item, String>>| {
                out.extend(items.into_iter().filter_map(|r| match r {
                    Ok(i) => finish(i, files).map(Ok),
                    Err(e) => Some(Err(format!("a MARC section: {e}"))),
                }));
            };
            match xml::elements(wrap).find(|c| matches!(c.tag_name().name(), "xmlData" | "binData")) {
                Some(d) if d.tag_name().name() == "binData" => {
                    let Some(bytes) = base64(&xml::text(d)) else {
                        out.push(Err("a MARC section's base64 data can't be read".into()));
                        return;
                    };
                    match std::str::from_utf8(&bytes).ok().filter(|t| t.trim_start().starts_with('<')) {
                        Some(text) => match xml::parse_file(text) {
                            Ok(doc) => finished(crate::marcxml::items_in(doc.root()), out),
                            Err(e) => out.push(Err(format!("a MARC section: {e}"))),
                        },
                        None => finished(crate::marc::read(&bytes), out),
                    }
                }
                Some(d) => finished(crate::marcxml::items_in(d), out),
                None => finished(crate::marcxml::items_in(wrap), out),
            }
        }
        "OTHER" => {}
        _ => out.push(Err(format!("the metadata type {kind} isn't read"))),
    }
}

/// Every `mets` of the file, each of its MODS sections an item.
pub fn read(doc: &roxmltree::Document) -> Vec<Result<Item, String>> {
    let mut out = Vec::new();
    for mets in doc.root().descendants().filter(|n| n.is_element() && n.tag_name().name() == "mets") {
        let files = attachments(mets);
        for dmd in xml::descendants(mets, "dmdSec") {
            section(dmd, &files, &mut out);
        }
    }
    out
}
