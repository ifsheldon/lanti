//! `update`: replaces this CLI with our newest GitHub release's, verified as the app's updater
//! verifies its own (`reader_release::cli`): the release key's signature over the release's
//! checksums, the download's SHA-256, and that it's a program for this platform (with Apple's or
//! Microsoft's signature, once ours have them). Only an install this user
//! may replace in place is replaced; one a package manager put there (a link, Homebrew's, Nix's,
//! a package's in `/usr/bin`, the one inside the macOS app) says how to update it instead. Never an `mcp` tool or a `batch` job:
//! what a document or a prompt asks for must not replace the program.

use crate::out::{BIN, Fail, line, note, print_json, schema};
use crate::{Global, brand};
use clap::Args;
use reader_release::{cli, sums, transport};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// build.rs: set when the Release workflow stamped this build's version (`READER_VERSION`). One
/// built from a checkout checks, but doesn't replace itself.
const RELEASE_BUILD: bool = option_env!("READER_RELEASE_BUILD").is_some();
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Args, Debug)]
pub struct UpdateArgs {
    /// Only say whether a newer release is out; nothing is downloaded or replaced.
    #[arg(long)]
    pub check: bool,
}

/// The one channel we publish.
const CHANNEL: &str = "stable";

/// `reader.update/1`
#[derive(Serialize, JsonSchema)]
pub struct UpdateDoc {
    schema: String,
    /// The version running.
    current: String,
    /// The newest release.
    latest: String,
    channel: String,
    /// Nothing newer to take: the newest release is this one, or older (never taken).
    up_to_date: bool,
    /// The CLI was replaced with `latest` (never with --check).
    updated: bool,
    /// The file replaced.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

/// A folder of this run's own for the downloads (no one else's to write), removed when it's done.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, Fail> {
        use std::hash::{BuildHasher, Hasher};
        // The standard library's hasher keys come from the OS's random source.
        let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
        let dir = std::env::temp_dir().join(format!("{}-update-{n:016x}", brand::BUNDLE_ID));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        // Never one that's there already.
        b.create(&dir).map_err(|e| Fail::io(format!("can't make {}: {e}", dir.display())))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// How to install a release instead: the newest one's install script.
fn install_hint() -> String {
    let base = format!("{}/releases/latest/download", brand::SOURCE);
    if cfg!(windows) { format!("install a release: irm {base}/install.ps1 | iex") } else { format!("install a release: curl -fsSL {base}/install.sh | sh") }
}

pub fn run(a: &UpdateArgs, g: &Global) -> Result<(), Fail> {
    let app = brand::NAME.to_lowercase();
    let platform = cli::platform().ok_or_else(|| Fail::unsupported(format!("there's no release of {BIN} for this platform")))?;
    // `READER_RELEASE_BASE_URL` (HTTPS only) points at another server, as the app's updater takes it.
    let base = std::env::var(brand::env_var("RELEASE_BASE_URL")).ok();
    let url = reader_release::manifest_url(base.as_deref(), brand::SOURCE, cli::ARTIFACT);
    let user_agent = transport::user_agent(&format!("{app}-cli"), CHANNEL, VERSION);
    let scratch = Scratch::new()?;
    let manifest = transport::ManifestCache::default().fetch(&url, &user_agent, &scratch.0, MANIFEST_TIMEOUT).map_err(|e| {
        let message = if e == transport::NOT_FOUND { "there's no release with a CLI to update to yet".to_string() } else { format!("can't read the newest release: {e}") };
        Fail::new("network", 8, message)
    })?;
    let offer = cli::offer(&app, CHANNEL, &url, &manifest, VERSION, platform).map_err(|e| Fail::new("untrusted_release", 6, e))?;
    let older = cli::older(&offer.version, VERSION);
    let mut doc = UpdateDoc { schema: schema("update"), current: VERSION.into(), latest: offer.version.clone(), channel: CHANNEL.into(), up_to_date: offer.version == VERSION || older, updated: false, path: None };
    if a.check || doc.up_to_date {
        return report(&doc, g, older);
    }
    if !RELEASE_BUILD {
        return Err(Fail::unsupported(format!("this {BIN} was built from source, so it doesn't replace itself")).hint(install_hint()));
    }
    // Where it really is: a link to it (Homebrew's `bin`, a person's own) is resolved, so a package
    // manager's tree is found and refused, and a person's own file is the one replaced.
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| Fail::io(format!("can't find this {BIN}: {e}")))?;
    let installed = cli::installed(&exe).map_err(|e| Fail::new("not_replaceable", 6, e))?;
    note(format!("Downloading {BIN} {}…", offer.version));
    let failed = |e: String| Fail::new("update_failed", 6, e);
    let key = sums::release_key().ok_or_else(|| failed("the release key doesn't read".into()))?;
    let canceled = AtomicBool::new(false);
    let progress = |_, _| {};
    let fetch = cli::Fetch { user_agent: &user_agent, dir: &scratch.0, canceled: &canceled, progress: &progress };
    let download = cli::download(&fetch, &offer, BIN, platform, &key).map_err(failed)?;
    let binary = cli::unpack(&download, BIN, brand::BUNDLE_ID, platform).map_err(failed)?;
    let staged = cli::stage(&installed, &binary, &offer.version).map_err(failed)?;
    cli::swap(&staged).map_err(failed)?;
    cli::finish(&installed.path, None);
    doc.updated = true;
    // Without Windows' verbatim prefix (`\\?\`), which canonicalizing adds.
    let path = installed.path.display().to_string();
    doc.path = Some(path.strip_prefix(r"\\?\").map(str::to_owned).unwrap_or(path));
    // glibc Linux's install.sh puts the app beside the CLI; the app updates itself.
    let desktop = installed.path.with_file_name(format!("{app}-desktop"));
    if desktop.is_file() {
        note(format!("The app beside it, {}, updates itself (and the CLI with it).", desktop.display()));
    }
    report(&doc, g, false)
}

fn report(doc: &UpdateDoc, g: &Global, older: bool) -> Result<(), Fail> {
    if g.json {
        return print_json(doc);
    }
    let (current, latest) = (&doc.current, &doc.latest);
    line(match () {
        _ if doc.updated => format!("Updated {BIN} {current} to {latest} at {}", doc.path.as_deref().unwrap_or_default()),
        _ if older => format!("{BIN} {current} is newer than the newest release, {latest}: left as it is"),
        _ if doc.up_to_date => format!("{BIN} {current} is up to date"),
        _ => format!("{BIN} {latest} is out; this is {current}: `{BIN} update` installs it"),
    })
}
