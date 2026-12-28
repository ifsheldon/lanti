# ref-styles

Writes citations and bibliographies in the styles of the [CSL project](https://citationstyles.org): APA, IEEE, Chicago and
the thousands of others.

It is a port of [citeproc-js](https://github.com/Juris-M/citeproc-js), the processor [Zotero](https://www.zotero.org) uses. A
text comes out as it does there, except where the CSL specification and the style guides are clear that it is wrong there. The
crate is part of [Lanti](https://github.com/ifsheldon/lanti), a reference manager and PDF reader. It has no network, touches no
files, and contains no unsafe code.

## Write a citation and a bibliography

```rust
use ref_styles::{Citation, Cite, Engine, Format, Item, Options, Particles, Style};
use serde_json::json;

// The text of a `.csl` file.
let style = Style::parse(r#"<style xmlns="http://purl.org/net/xbiblio/csl" version="1.0" class="in-text">
  <info><id>tiny</id><title>A tiny style</title></info>
  <macro name="who-when">
    <names variable="author"><name form="short"/></names>
    <date variable="issued" prefix=" "><date-part name="year"/></date>
  </macro>
  <citation><layout prefix="(" suffix=")" delimiter="; "><text macro="who-when"/></layout></citation>
  <bibliography><layout suffix="."><text macro="who-when"/><text variable="title" font-style="italic" prefix=". "/></layout></bibliography>
</style>"#)?;
assert_eq!(style.info().title, "A tiny style");

// The words of a language, from its name: here one without any.
let locales = |lang: &str| (lang == "en-US").then_some(r#"<locale xmlns="http://purl.org/net/xbiblio/csl"/>"#);
let mut engine = Engine::new(&style, &locales, Options::new().format(Format::Markdown))?;

let doe = json!({ "id": "doe", "type": "book", "title": "On Birds", "author": [{ "family": "Doe", "given": "Jane" }], "issued": { "date-parts": [[1999]] } });
engine.set_items(vec![Item::from_csl_json(&doe, Particles::Apart)?])?;

let citation = engine.citations(&[Citation::new(vec![Cite::new(0)])])?;
assert_eq!(citation, [Some("(Doe 1999)".to_owned())]);

let bibliography = engine.bibliography()?.expect("the style has one");
assert_eq!(bibliography.entries[0].text.trim(), "Doe 1999. *On Birds*.");
# Ok::<(), Box<dyn std::error::Error>>(())
```

The styles and the locales are files of the CSL project
([styles](https://github.com/citation-style-language/styles), [locales](https://github.com/citation-style-language/locales)).
None come with the crate, and neither do the short names of journals: `Options::shorten` takes them from the caller.

Items are CSL JSON, which `ref-formats` writes from BibTeX, RIS and others.

## Styles

Styles of CSL 1.0 and its later versions are read, and of CSL-M what the Chinese styles need: a layout for each language. CSL
0.8, from before 2010, is refused. A dependent style names another one that has its format; `Info::parse` says which.

`Style::missing_macros` tells what is wrong with a style that can still be used. Errors say what is wrong with one that can't.

## How long it takes

Styles and items may be anyone's, so what they can take is limited. Each time an item is run through a layout, for an entry or
a cite, the style has 20,000 steps and 4 MB of text at most, and later runs get back 2,000 steps and 256 KB each. The styles in
use take 300 steps at most. One that needs more ends the call in `Error::Endless`, and never hangs.

The time of a citation grows with its cites, and that of a list with its items: 1,000 take a tenth to a quarter of a second in the
usual styles, and three seconds when all of them have the same 30 authors, whom a style may have to tell apart.

## Versions

Until 1.0 a new minor version (0.2, 0.3) may change the interface, and a patch version doesn't. What a text comes out as may
change in any version, since citeproc-js and Zotero are followed.

## Licence

AGPL-3.0-or-later. citeproc-js, which it is ported from, is under the CPAL 1.0 or the AGPL 3, at one's choice: Copyright © 2009-2019 Frank
Bennett.
