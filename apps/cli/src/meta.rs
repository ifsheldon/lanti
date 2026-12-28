//! Self-description for agents: `commands` (every command, flag and output schema, generated
//! from the same definitions clap parses) and `schema` (JSON Schemas of the outputs, generated
//! from the output types).

use crate::out::{Fail, line, print_json, schema as schema_name};
use crate::{Cli, Global, cmd};
use clap::{Args, CommandFactory};
use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde::Serialize;

/// What each command is, beyond its flags.
pub struct CmdMeta {
    pub name: &'static str,
    pub category: &'static str,
    /// Writes files (supports --dry-run; never overwrites inputs without --in-place).
    pub writes: bool,
    /// Prints one JSON record per page (JSON Lines) rather than one document per file.
    pub streams: bool,
    pub experimental: bool,
    pub outputs: &'static [&'static str],
}

const fn m(name: &'static str, category: &'static str, writes: bool, streams: bool, outputs: &'static [&'static str]) -> CmdMeta {
    CmdMeta { name, category, writes, streams, experimental: false, outputs }
}

pub const META: &[CmdMeta] = &[
    m("info", "inspect", false, false, &["info"]),
    m("standards", "inspect", false, false, &["standards"]),
    m("synctex", "inspect", false, false, &["synctex"]),
    m("outline", "inspect", true, false, &["outline", "bookmarks", "write"]),
    m("links", "inspect", false, false, &["links"]),
    m("annotations", "inspect", false, false, &["annotations", "lib-annotations"]),
    m("forms", "inspect", false, false, &["forms"]),
    m("verify", "inspect", true, false, &["signatures"]),
    m("signatures", "inspect", true, false, &["signatures"]),
    m("form", "transform", true, false, &["write"]),
    m("scripts", "inspect", false, false, &["scripts"]),
    m("script", "transform", true, false, &["write"]),
    m("attachments", "inspect", true, false, &["attachments"]),
    m("media", "inspect", true, false, &["media", "write"]),
    m("fonts", "inspect", false, false, &["fonts"]),
    m("runs", "inspect", false, false, &["runs"]),
    m("blocks", "inspect", false, false, &["blocks"]),
    m("images", "inspect", true, false, &["images"]),
    m("models", "inspect", false, false, &["models"]),
    m("layers", "inspect", false, false, &["layers"]),
    m("destinations", "inspect", false, false, &["destinations"]),
    m("labels", "inspect", false, false, &["labels"]),
    m("text", "text", false, true, &["text"]),
    m("words", "text", false, true, &["words"]),
    m("export", "text", true, false, &["export"]),
    m("chars", "text", false, true, &["chars"]),
    m("hidden", "text", false, true, &["hidden"]),
    m("search", "text", false, false, &["search"]),
    m("find", "text", false, false, &["find"]),
    m("grep", "text", false, true, &["grep"]),
    m("ocr", "text", true, true, &["ocr"]),
    m("render", "render", true, false, &["render"]),
    m("diff", "render", true, false, &["diff"]),
    m("textdiff", "text", false, false, &["textdiff"]),
    m("split", "transform", true, false, &["write"]),
    m("merge", "transform", true, false, &["write"]),
    m("pages", "transform", true, false, &["write"]),
    m("rotate", "transform", true, false, &["write"]),
    m("crop", "transform", true, false, &["write"]),
    m("resize", "transform", true, false, &["write"]),
    m("nup", "transform", true, false, &["write"]),
    m("booklet", "transform", true, false, &["write"]),
    m("margins", "transform", true, false, &["write"]),
    m("watermarks", "transform", true, false, &["watermarks", "write"]),
    m("header-footer", "transform", true, false, &["write"]),
    m("greyscale", "transform", true, false, &["write"]),
    m("pdfa", "transform", true, false, &["pdfa", "write"]),
    m("compress", "transform", true, false, &["write"]),
    m("optimize", "transform", true, false, &["write"]),
    m("decrypt", "transform", true, false, &["write"]),
    m("repair", "transform", true, false, &["repair"]),
    m("encrypt", "transform", true, false, &["write"]),
    m("metadata", "transform", true, false, &["metadata", "write"]),
    m("layer", "transform", true, false, &["write"]),
    m("attach", "transform", true, false, &["write"]),
    m("dest", "transform", true, false, &["write"]),
    m("page-labels", "transform", true, false, &["write"]),
    m("viewer", "transform", true, false, &["write"]),
    m("transition", "transform", true, false, &["write"]),
    m("stamp", "transform", true, false, &["write"]),
    m("number", "transform", true, false, &["write"]),
    m("link", "transform", true, false, &["write"]),
    m("certs", "transform", true, false, &["certificates", "certificate"]),
    m("sign", "transform", true, false, &["write", "certificates", "pkcs11-tokens"]),
    m("annotate", "transform", true, false, &["write", "lib-annotate", "lib-annotate-export", "lib-annotate-import"]),
    m("takeoff", "inspect", true, false, &["takeoff"]),
    m("overlay", "transform", true, false, &["overlay"]),
    m("replace-pages", "transform", true, false, &["replace-pages"]),
    m("scale", "transform", true, false, &["scale", "write"]),
    m("measure", "transform", true, false, &["write"]),
    m("images-to-pdf", "transform", true, false, &["write"]),
    m("create", "transform", true, false, &["write"]),
    m("draw", "transform", true, false, &["write"]),
    m("add-text", "transform", true, false, &["write"]),
    m("add-image", "transform", true, false, &["write"]),
    m("edit-image", "transform", true, false, &["write"]),
    m("move-text", "transform", true, false, &["write"]),
    m("edit-text", "transform", true, false, &["write"]),
    m("edit-table", "transform", true, false, &["write"]),
    m("replace", "transform", true, false, &["write"]),
    m("accessibility-repair", "transform", true, false, &["write"]),
    m("print", "render", true, false, &["write", "print-job"]),
    m("printers", "render", false, false, &["printers"]),
    m("scan", "transform", true, true, &["scan-event", "scan-devices", "scan-status"]),
    CmdMeta { name: "redact", category: "transform", writes: true, streams: false, experimental: true, outputs: &["write"] },
    m("lib", "library", true, false, &["lib-init", "lib-list", "lib-shelf", "lib-show", "lib-search", "lib-check", "lib-bib", "lib-cite", "lib-style-search", "lib-style-add", "lib-style-remove", "lib-style-check", "lib-rename", "lib-add", "lib-fetch", "lib-complete", "lib-relocate", "lib-export", "lib-copy", "lib-move", "lib-link", "lib-unlink", "lib-delete", "lib-collection-rename", "lib-tag", "lib-relate", "lib-merge", "lib-import", "lib-connector", "lib-file-show", "lib-file-convert", "lib-file-rekey", "lib-file-edit", "lib-file-duplicates"]),
    m("skill", "library", true, false, &["lib-skill"]),
    m("default-app", "library", true, false, &["lib-default-app"]),
    m("paths", "library", false, false, &["lib-paths"]),
    m("plugin", "agent", true, false, &["plugin"]),
    m("commands", "agent", false, false, &["commands"]),
    m("schema", "agent", false, false, &[]),
    m("batch", "agent", true, true, &["batch"]),
    m("mcp", "agent", false, false, &[]),
    m("update", "maintenance", true, false, &["update"]),
];

pub fn meta(name: &str) -> Option<&'static CmdMeta> {
    META.iter().find(|m| m.name == name)
}

/// The flags through which a command writes files.
const WRITING_ARGS: &[&str] = &["output", "in_place", "extract", "images_dir", "printer", "default_printer", "csv", "summary_pdf"];

/// Whether command `c` can write files: its table entry says so, or it takes a flag that does.
/// What MCP's tool hints are made from, so a command missing from [`META`] is never offered as
/// read-only.
pub fn writes(c: &clap::Command) -> bool {
    meta(c.get_name()).is_some_and(|m| m.writes) || c.get_arguments().any(|a| WRITING_ARGS.contains(&a.get_id().as_str()))
}

/// The full versioned schema name for a short name (`diff` -> `reader.diff/2`, others `/1`).
pub fn schema_id(short: &str) -> String {
    match short {
        "diff" => "reader.diff/2".into(),
        s if cmd::library::own_schema(s) => cmd::library::schema(s),
        _ => schema_name(short),
    }
}

/// `schemars::schema_for!`, but of what is written: that one describes what could be read back,
/// where a field left out when it is empty is still required, and the outputs didn't validate.
macro_rules! schema_for {
    ($t:ty) => {
        SchemaSettings::default().for_serialize().into_generator().into_root_schema_for::<$t>()
    };
}

/// The JSON Schema of an output, by short name (`info`) or full name (`reader.info/1`).
pub fn schema_of(name: &str) -> Option<Schema> {
    // The library's file formats first, by file name too (`annotation.jsonc`): the project file's
    // starts as our schemas' names do.
    if let Some(s) = crate::cmd::library::file_schema::schema(name) {
        return Some(s);
    }
    let short = name.strip_prefix("reader.").or_else(|| name.strip_prefix(cmd::library::SCHEMA_PREFIX)).unwrap_or(name);
    let short = short.split('/').next().unwrap_or(short);
    Some(match short {
        "info" => schema_for!(cmd::info::Info),
        "standards" => schema_for!(reader_ops::inspect::StandardsReport),
        "synctex" => schema_for!(cmd::synctex::SynctexDoc),
        "outline" => schema_for!(cmd::inspect::OutlineDoc),
        "links" => schema_for!(cmd::inspect::LinksDoc),
        "annotations" => schema_for!(cmd::inspect::AnnotationsDoc),
        "certificate" => schema_for!(cmd::sign::Created),
        "certificates" => schema_for!(cmd::sign::Certificates),
        "pkcs11-tokens" => schema_for!(cmd::sign::Tokens),
        "signatures" => schema_for!(cmd::signatures::SignaturesDoc),
        "forms" => schema_for!(cmd::inspect::FormsDoc),
        "scripts" => schema_for!(cmd::script::ScriptsDoc),
        "attachments" => schema_for!(cmd::inspect::AttachmentsDoc),
        "fonts" => schema_for!(cmd::inspect::FontsDoc),
        "runs" => schema_for!(cmd::inspect::RunsDoc),
        "blocks" => schema_for!(cmd::inspect::BlocksDoc),
        "layers" => schema_for!(cmd::inspect::LayersDoc),
        "destinations" => schema_for!(cmd::inspect::DestinationsDoc),
        "labels" => schema_for!(cmd::inspect::LabelsDoc),
        "images" => schema_for!(cmd::images::ImagesDoc),
        "media" => schema_for!(cmd::media::MediaDoc),
        "models" => schema_for!(cmd::models::ModelsDoc),
        "text" => schema_for!(cmd::text::PageText),
        "words" => schema_for!(cmd::text::PageWords),
        "export" => schema_for!(cmd::export::ExportDoc),
        "chars" => schema_for!(cmd::text::PageChars),
        "hidden" => schema_for!(cmd::text::PageHidden),
        "search" => schema_for!(cmd::search::SearchResult),
        "find" => schema_for!(cmd::find::FindDoc),
        "grep" => schema_for!(cmd::search::GrepLine),
        "ocr" => schema_for!(lanti_library_pdf::ocr::PageOcr),
        "render" => schema_for!(cmd::render::Rendered),
        "write" => schema_for!(crate::write::WriteReport),
        "repair" => schema_for!(cmd::repair::RepairDoc),
        "plugin" => schema_for!(cmd::plugin::PluginDoc),
        "error" => schema_for!(ErrorSchema),
        "batch" => schema_for!(crate::batch::BatchResult),
        "commands" => schema_for!(CommandsDoc),
        _ => return extra_schema(short, name.split('/').nth(1)),
    })
}

fn extra_schema(short: &str, version: Option<&str>) -> Option<Schema> {
    Some(match short {
        // `diff --json` prints `reader.diff/2`; `--schema 1` the visual diff.
        "diff" if version == Some("1") => schema_for!(cmd::diff::DiffDoc),
        "diff" => schema_for!(cmd::diff::ChangesDoc),
        "textdiff" => schema_for!(cmd::diff::TextdiffDoc),
        "metadata" => schema_for!(cmd::edit::MetadataDoc),
        "watermarks" => schema_for!(cmd::p1::WatermarkDoc),
        "pdfa" => schema_for!(cmd::p1::PdfaDoc),
        "bookmarks" => schema_for!(cmd::outline::BookmarksDoc),
        "scan-event" => schema_for!(cmd::scan::ScanEvent),
        "scan-devices" => schema_for!(cmd::scan::DevicesDoc),
        "scan-status" => schema_for!(cmd::scan::StatusDoc),
        "print-job" => schema_for!(cmd::print::PrintJobDoc),
        "printers" => schema_for!(cmd::print::PrintersDoc),
        "update" => schema_for!(cmd::update::UpdateDoc),
        "takeoff" => schema_for!(cmd::takeoff::TakeoffDoc),
        "overlay" => schema_for!(cmd::overlay::OverlayDoc),
        "replace-pages" => schema_for!(cmd::overlay::ReplacePagesDoc),
        "scale" => schema_for!(cmd::takeoff::ScaleDoc),
        "lib-init" => schema_for!(cmd::library::init::LibInitDoc),
        "lib-list" => schema_for!(cmd::library::list::LibListDoc),
        "lib-shelf" => schema_for!(cmd::library::list::LibShelfDoc),
        "lib-show" => schema_for!(cmd::library::show::LibShowDoc),
        "lib-search" => schema_for!(cmd::library::list::LibSearchDoc),
        "lib-check" => schema_for!(cmd::library::check::LibCheckDoc),
        "lib-bib" => schema_for!(cmd::library::bib::LibBibDoc),
        "lib-cite" => schema_for!(cmd::library::cite::LibCiteDoc),
        "lib-style-search" => schema_for!(cmd::library::style::LibStyleSearchDoc),
        "lib-style-add" => schema_for!(cmd::library::style::LibStyleAddDoc),
        "lib-style-remove" => schema_for!(cmd::library::style::LibStyleRemoveDoc),
        "lib-style-check" => schema_for!(cmd::library::style::LibStyleCheckDoc),
        "lib-rename" => schema_for!(cmd::library::rename::LibRenameDoc),
        "lib-add" => schema_for!(cmd::library::ingest::LibAddDoc),
        "lib-fetch" => schema_for!(cmd::library::ingest::LibFetchDoc),
        "lib-complete" => schema_for!(cmd::library::ingest::LibCompleteDoc),
        "lib-copy" | "lib-move" | "lib-link" => schema_for!(cmd::library::transfer::LibTransferDoc),
        "lib-delete" => schema_for!(cmd::library::delete::LibDeleteDoc),
        "lib-unlink" => schema_for!(cmd::library::transfer::LibUnlinkDoc),
        "lib-collection-rename" => schema_for!(cmd::library::collection::LibCollectionRenameDoc),
        "lib-tag" => schema_for!(cmd::library::tag::LibTagDoc),
        "lib-relate" => schema_for!(cmd::library::relate::LibRelateDoc),
        "lib-merge" => schema_for!(cmd::library::merge::LibMergeDoc),
        "lib-import" => schema_for!(cmd::library::import::LibImportDoc),
        "lib-connector" => schema_for!(cmd::library::connector::LibConnectorDoc),
        "lib-file-show" => schema_for!(cmd::library::file::LibFileShowDoc),
        "lib-file-convert" => schema_for!(cmd::library::file::LibFileConvertDoc),
        "lib-file-rekey" => schema_for!(cmd::library::file::LibFileRekeyDoc),
        "lib-file-edit" => schema_for!(cmd::library::file::LibFileEditDoc),
        "lib-file-duplicates" => schema_for!(cmd::library::file::LibFileDuplicatesDoc),
        "lib-annotate" => schema_for!(cmd::library::annotations::LibAnnotateDoc),
        "lib-annotate-export" => schema_for!(cmd::library::annotations::exchange::LibAnnotateExportDoc),
        "lib-annotate-import" => schema_for!(cmd::library::annotations::exchange::LibAnnotateImportDoc),
        "lib-export" => schema_for!(cmd::library::export::LibExportDoc),
        "lib-annotations" => schema_for!(cmd::library::annotations::list::LibAnnotationsDoc),
        "lib-skill" => schema_for!(cmd::library::skill::LibSkillDoc),
        "lib-default-app" => schema_for!(cmd::library::default_app::DefaultAppDoc),
        "lib-paths" => schema_for!(cmd::library::paths::LibPathsDoc),
        "lib-relocate" => schema_for!(cmd::library::annotations::relocate::LibRelocateDoc),
        // By its full name (`lanti.lib-file-ref/1`).
        _ => return crate::cmd::library::file_schema::schema(short),
    })
}

/// Every schema name the CLI emits.
pub const SCHEMAS: &[&str] = &[
    "info", "standards", "synctex", "outline", "links", "annotations", "forms", "scripts", "attachments", "media", "fonts", "runs", "blocks", "layers", "destinations", "labels", "images", "models", "text", "export", "words", "chars", "hidden", "search", "find", "grep", "ocr", "render", "diff",
    "textdiff", "write", "certificate", "certificates", "pkcs11-tokens", "signatures", "repair", "metadata", "bookmarks", "watermarks", "pdfa", "scan-event", "scan-devices", "scan-status", "print-job", "printers", "takeoff", "scale", "overlay", "replace-pages", "plugin", "lib-init", "lib-list", "lib-shelf", "lib-show", "lib-search", "lib-check", "lib-bib", "lib-cite", "lib-style-search", "lib-style-add", "lib-style-remove", "lib-style-check", "lib-rename", "lib-add", "lib-fetch", "lib-complete", "lib-copy", "lib-move", "lib-link", "lib-unlink", "lib-delete", "lib-collection-rename", "lib-tag", "lib-relate", "lib-merge", "lib-import", "lib-connector", "lib-file-show", "lib-file-convert", "lib-file-rekey", "lib-file-edit", "lib-file-duplicates", "lib-annotate", "lib-annotate-export", "lib-annotate-import", "lib-annotations", "lib-relocate", "lib-export", "lib-skill", "lib-default-app", "lib-paths", "lib-file-annotation", "lib-file-ref", "lib-file-metadata", "lib-file-lock", "lib-file-link", "lib-file-project", "lib-file-registry", "batch", "commands", "update", "error",
];

/// `reader.error/1`, on stderr.
#[derive(Serialize, JsonSchema)]
#[allow(dead_code)]
struct ErrorSchema {
    schema: String,
    error: ErrorBody,
}

#[derive(Serialize, JsonSchema)]
#[allow(dead_code)]
struct ErrorBody {
    /// Stable code: `invalid_argument`, `page_out_of_range`, `io`, `invalid_pdf`, `truncated`, `encrypted`, `render_failed`, `unsupported`, `cancelled`, `would_overwrite_input`, `write_failed`; from the library, `library_attachment`, `attachment_missing`, `quote_not_found`, `quote_ambiguous`, `no_such_item`, `not_a_project`; from `mcp`, `outside_root`, `output_too_large`, `busy`, `internal`; from `update`, `network`, `untrusted_release`, `not_replaceable`, `update_failed`.
    code: String,
    message: String,
    /// What to do instead, when there is something to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    /// The input the error is about, in a many-file run.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct ArgDoc {
    name: String,
    /// `positional`, `option` (takes a value) or `flag`.
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<char>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value_name: Option<String>,
    help: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    required: bool,
    /// Takes several values (repeat the flag or comma-separate where noted).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    multiple: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<String>,
    /// Accepted by every command (before or after the command name).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    global: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    env: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct CommandDoc {
    name: String,
    about: String,
    category: &'static str,
    writes: bool,
    streams: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    experimental: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    /// Schemas of what it prints with --json.
    outputs: Vec<String>,
    args: Vec<ArgDoc>,
    /// The commands inside it (`lib add`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    actions: Vec<ActionDoc>,
}

/// A command inside another; the global flags work here too, and are listed with the outer one.
#[derive(Serialize, JsonSchema)]
struct ActionDoc {
    name: String,
    about: String,
    args: Vec<ArgDoc>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    actions: Vec<ActionDoc>,
}

#[derive(Serialize, JsonSchema)]
struct ExitDoc {
    exit: u8,
    codes: Vec<&'static str>,
    meaning: &'static str,
}

/// `reader.commands/1`
#[derive(Serialize, JsonSchema)]
pub struct CommandsDoc {
    schema: String,
    name: String,
    version: String,
    commands: Vec<CommandDoc>,
    exit_codes: Vec<ExitDoc>,
}

fn arg_doc(a: &clap::Arg) -> ArgDoc {
    let positional = a.is_positional();
    let takes = a.get_action().takes_values();
    let multiple = matches!(a.get_action(), clap::ArgAction::Append) || a.get_num_args().is_some_and(|n| n.max_values() > 1) || a.get_value_delimiter().is_some();
    let defaults: Vec<String> = a.get_default_values().iter().map(|v| v.to_string_lossy().into_owned()).collect();
    ArgDoc {
        name: a.get_id().to_string(),
        kind: if positional { "positional" } else if takes { "option" } else { "flag" },
        long: a.get_long().map(String::from),
        short: a.get_short(),
        value_name: a.get_value_names().and_then(|v| v.first()).map(|s| s.to_string()),
        help: a.get_help().map(|h| h.to_string()).unwrap_or_default(),
        required: a.is_required_set(),
        multiple,
        default: (!defaults.is_empty() && takes).then(|| defaults.join(",")),
        choices: if takes { a.get_possible_values().iter().filter(|v| !v.is_hide_set()).map(|v| v.get_name().to_string()).collect() } else { vec![] },
        global: a.is_global_set(),
        env: a.get_env().map(|e| e.to_string_lossy().into_owned()),
    }
}

fn actions(c: &clap::Command) -> Vec<ActionDoc> {
    let own = |a: &&clap::Arg| !a.is_global_set() && !a.is_hide_set() && !matches!(a.get_id().as_str(), "help" | "version");
    c.get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .map(|c| ActionDoc { name: c.get_name().to_string(), about: c.get_about().map(|s| s.to_string()).unwrap_or_default(), args: c.get_arguments().filter(own).map(arg_doc).collect(), actions: actions(c) })
        .collect()
}

pub fn commands_doc() -> CommandsDoc {
    let mut root = Cli::command();
    root.build();
    let commands = root
        .get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .map(|c| {
            let me = meta(c.get_name());
            CommandDoc {
                name: c.get_name().to_string(),
                about: c.get_about().map(|s| s.to_string()).unwrap_or_default(),
                category: me.map_or("other", |m| m.category),
                writes: writes(c),
                streams: me.is_some_and(|m| m.streams),
                experimental: me.is_some_and(|m| m.experimental),
                aliases: c.get_visible_aliases().map(String::from).collect(),
                outputs: me.map(|m| m.outputs.iter().map(|o| schema_id(o)).collect()).unwrap_or_default(),
                args: c.get_arguments().filter(|a| !matches!(a.get_id().as_str(), "help" | "version") && !a.is_hide_set()).map(arg_doc).collect(),
                actions: actions(c),
            }
        })
        .collect();
    CommandsDoc {
        schema: schema_name("commands"),
        name: root.get_name().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        commands,
        exit_codes: exit_codes(),
    }
}

/// Every error code and its exit status. The library's commands take theirs from here too
/// (`exit_of`).
fn exit_codes() -> Vec<ExitDoc> {
    vec![
        ExitDoc { exit: 0, codes: vec![], meaning: "success (also when stdout's reader goes away, as with | head)" },
        ExitDoc { exit: 1, codes: vec!["no_match", "different", "validation_failed", "verification_failed", "problems_found", "duplicate", "other_version", "not_found", "unrecognized", "no_text", "no_url", "hash_mismatch", "skill_exists", "would_lose", "bad_links", "nothing_to_cite"], meaning: "grep found nothing; diff and textdiff found differences; a form's validation rejected a value; signature verification failed or unsupported; lib check found errors; lib add, complete, fetch and import folder: the project has the paper already (for import folder that is no failure), or another arXiv version of it, no source knows it, it isn't recognised, a folder has no PDFs, lock.toml gives no URL, or the bytes aren't the ones lock.toml lists; skill install: a skill of that name that isn't this one is there; lib file convert --strict: something would be lost; lib cite: none of the items reads, or there are none; lib rename, move, unlink, delete and collection rename: it is done, but links to it couldn't be put right" },
        ExitDoc { exit: 2, codes: vec!["invalid_argument", "page_out_of_range", "would_overwrite_input", "outside_root", "certificate", "not_a_project", "project_exists", "is_project", "inside_project", "no_such_item", "invalid_key", "key_exists", "no_global_project", "no_such_annotation", "not_incomplete", "library_attachment", "attachment_missing", "read_only", "not_in_annotation_file", "library_file", "quote_not_found", "quote_ambiguous", "annotations_differ", "no_such_task", "no_such_collection", "not_in_collection", "outside_project", "into_itself", "no_zotero", "no_such_library", "no_such_style", "style_comes_with", "style_outside", "password_file", "plugin_package", "no_session", "session_exists"], meaning: "bad arguments or signing identity (and a library attachment or a file the library keeps itself, which are never written, nor its own annotations; what an annotation file has no place for; a quote that matches no place or several; a PDF whose XFDF and pages differ)" },
        ExitDoc { exit: 3, codes: vec!["io", "read_only_file", "trash", "changed", "locked", "project_busy", "port_in_use", "zotero_busy"], meaning: "reading or writing a file failed, or it changed meanwhile; the system's trash didn't take it; another program kept changing the project past the wait; lib connector's port is taken; the app-state store was kept busy by another process past the wait; Zotero kept writing to its library" },
        ExitDoc { exit: 4, codes: vec!["invalid_pdf", "truncated", "unparseable", "invalid_project", "invalid_registry", "duplicate_key", "not_a_pdf", "unreadable", "corrupt", "newer_schema", "invalid_xfdf", "unsupported_zotero", "invalid_style", "style_too_old"], meaning: "not a PDF the engine can read, or one cut short before any of its pages; a library file that doesn't read, or a key two items hold; an app-state store that doesn't read or is a newer version's; an XFDF file that doesn't read; a Zotero library of a version this can't read; a citation style that can't be used" },
        ExitDoc { exit: 5, codes: vec!["encrypted"], meaning: "PDF password missing or wrong, or signing an encrypted PDF" },
        ExitDoc { exit: 6, codes: vec!["render_failed", "unsupported", "cancelled", "write_failed", "output_too_large", "busy", "link_broken", "link_failed", "engine", "internal", "limit", "redaction_incomplete", "plugin_denied", "plugin_limit", "plugin_script", "plugin_shader", "plugin_protocol", "plugin_unavailable", "plugin_proposal", "no_proposal", "no_texture", "untrusted_release", "not_replaceable", "update_failed", "printer_not_found", "no_default_printer", "print_unavailable", "print_failed"], meaning: "the operation failed" },
        ExitDoc { exit: 7, codes: vec!["scanner_not_found", "scanner_busy", "scanner_offline", "no_paper", "paper_jam", "double_feed", "cover_open", "scanner_error", "no_pages"], meaning: "the scanner isn't there, is in use, or needs the person at it" },
        ExitDoc { exit: 8, codes: vec!["network", "unavailable", "rejected", "too_large"], meaning: "the network or an online service failed, refused the request, or sent more than the limit (lib add, complete, fetch; update): try again later" },
    ]
}

/// The exit status of `code`: 6 for one the table leaves out.
pub fn exit_of(code: &str) -> u8 {
    exit_codes().iter().find(|e| e.codes.contains(&code)).map_or(6, |e| e.exit)
}

#[derive(Args, Debug)]
pub struct CommandsArgs {}

pub fn commands(_: &CommandsArgs, g: &Global) -> Result<(), Fail> {
    let doc = commands_doc();
    if g.json {
        return print_json(&doc);
    }
    let mut cat = "";
    for c in &doc.commands {
        if c.category != cat {
            cat = c.category;
            line(format!("{cat}:"))?;
        }
        line(format!("  {:<14} {}{}", c.name, if c.experimental { "[experimental] " } else { "" }, c.about))?;
    }
    Ok(())
}

#[derive(Args, Debug)]
pub struct SchemaArgs {
    /// A command (`info`) or schema name (`reader.info/1`). Omit with --all.
    pub name: Option<String>,
    /// Every schema, as one object keyed by schema name.
    #[arg(long, conflicts_with = "name")]
    pub all: bool,
}

pub fn schema(a: &SchemaArgs, _g: &Global) -> Result<(), Fail> {
    if a.all {
        let mut m = serde_json::Map::new();
        for s in SCHEMAS {
            if let Some(sc) = schema_of(s) {
                m.insert(schema_id(s), serde_json::to_value(sc).unwrap_or_default());
            }
        }
        return print_json(&m);
    }
    let name = a.name.as_deref().ok_or_else(|| Fail::usage("name a command or schema, or pass --all"))?;
    // A command name maps to its outputs.
    if let Some(me) = meta(name)
        && !me.outputs.is_empty()
    {
        if me.outputs.len() == 1 {
            return print_json(&schema_of(me.outputs[0]).expect("registered"));
        }
        let mut m = serde_json::Map::new();
        for o in me.outputs {
            m.insert(schema_id(o), serde_json::to_value(schema_of(o).expect("registered")).unwrap_or_default());
        }
        return print_json(&m);
    }
    match schema_of(name) {
        Some(s) => print_json(&s),
        None => Err(Fail::usage(format!("no schema called `{name}`")).hint(format!("schemas: {}", SCHEMAS.join(", ")))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command is in the table, and one that takes a writing flag says it writes (MCP's
    /// tool hints come from it: the security audit's H-7).
    #[test]
    fn every_command_says_whether_it_writes() {
        let mut root = Cli::command();
        root.build();
        for c in root.get_subcommands().filter(|c| c.get_name() != "help" && !c.is_hide_set()) {
            let me = meta(c.get_name()).unwrap_or_else(|| panic!("{} is missing from META", c.get_name()));
            let flags = c.get_arguments().any(|a| WRITING_ARGS.contains(&a.get_id().as_str()));
            assert!(!flags || me.writes, "{} takes a writing flag but META says it doesn't write", c.get_name());
        }
    }
}
