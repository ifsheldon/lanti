//! The table a Zotero translator has for its format's tags (`fieldMap`): which of Zotero's fields
//! a tag is, by the record's type.

/// A field, and the types it is for.
type Types = &'static [(&'static str, &'static [&'static str])];

/// A tag's mapping: one field for every type, or by type.
pub(crate) enum Map {
    All(&'static str),
    ByType {
        /// The field for types not listed (`__default`), unless excluded (`__exclude`).
        default: Option<&'static str>,
        exclude: &'static [&'static str],
        /// In the translator's order: the first that lists the type.
        types: Types,
    },
}

pub(crate) const fn by(types: Types) -> Map {
    Map::ByType { default: None, exclude: &[], types }
}

pub(crate) const fn by_default(default: &'static str, types: Types) -> Map {
    Map::ByType { default: Some(default), exclude: &[], types }
}

/// What `tag` is for the type `ty`, in Zotero's words (`creators/…`, `attachments/…` and
/// `unsupported/…` too).
pub(crate) fn field(map: &[(&str, Map)], ty: &str, tag: &str) -> Option<&'static str> {
    match &map.iter().find(|(t, _)| *t == tag)?.1 {
        Map::All(f) => Some(f),
        Map::ByType { default, exclude, types } => types.iter().find(|(_, list)| list.contains(&ty)).map(|(f, _)| *f).or_else(|| default.filter(|_| !exclude.contains(&ty))),
    }
}
