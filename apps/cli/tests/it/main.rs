//! The CLI's integration tests: the commands, their JSON and the policy checks.
//! Each file here was its own test binary, linked on its own; one binary links once.

mod common;
mod audit;
mod author_content;
mod author_document;
mod author_extras;
mod author_extras_two;
mod author_forms;
mod author_links_annots;
mod author_scripts;
mod author_showcase;
mod cli;
mod compress;
mod edit;
mod encrypted;
mod flow;
mod js;
mod library;
mod library_annotate;
mod library_connector;
mod library_file;
mod library_ingest;
mod library_lookup;
mod library_transfer;
mod library_zotero;
mod link_preview;
mod media;
mod policy;
mod scan;
mod security;
mod state;
mod signatures;
mod synctex;
mod text_edit;
mod update;
