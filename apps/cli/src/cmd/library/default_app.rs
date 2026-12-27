//! `default-app`: which app the system opens PDF and reference files with (`lanti_default_app`). The
//! app's settings do the same, and the two keep who had the files before in the same place.

use super::schema;
use crate::out::{Fail, line, note, print_json};
use crate::{Global, brand};
use clap::Args;
use lanti_default_app::{Answer, App, CHOOSES, Error, Kept, Kind, Status};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Args, Debug)]
pub struct DefaultAppArgs {
    /// Kinds of file to open with the app from now on: pdf, bib, ris, nbib, enw, ciw (commas between). On Windows only you can choose: its Default apps opens.
    #[arg(long, value_name = "KINDS", value_delimiter = ',', value_parser = kind)]
    set: Vec<&'static Kind>,
    /// Kinds of file to give back to the app that had them before --set.
    #[arg(long, value_name = "KINDS", value_delimiter = ',', value_parser = kind, conflicts_with = "set")]
    unset: Vec<&'static Kind>,
}

fn kind(s: &str) -> Result<&'static Kind, String> {
    let ext = s.trim().trim_start_matches('.').to_ascii_lowercase();
    lanti_default_app::all().find(|k| k.ext == ext).ok_or_else(|| format!("one of {}", lanti_default_app::all().map(|k| k.ext).collect::<Vec<_>>().join(", ")))
}

/// `default-app`: which app opens each kind of file.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "default-app")]
pub struct DefaultAppDoc {
    schema: String,
    /// Whether the app is installed where the system knows it: only then can it be a file's app.
    installed: bool,
    kinds: Vec<KindDoc>,
}

#[derive(Serialize, JsonSchema)]
struct KindDoc {
    ext: String,
    /// This app opens them.
    ours: bool,
    /// The app that does, by its name; none when the system asks.
    app: Option<String>,
}

pub fn run(a: &DefaultAppArgs, g: &Global) -> Result<(), Fail> {
    let app = App { id: brand::BUNDLE_ID, name: brand::NAME };
    let installed = lanti_default_app::installed(app);
    if !a.set.is_empty() || !a.unset.is_empty() {
        if !installed {
            return Err(Fail::unsupported(format!("the system doesn't know {} as an installed app", brand::NAME)).hint("install it first; on macOS, put it in Applications and open it once"));
        }
        change(a, app)?;
    }
    let kinds = lanti_default_app::all().map(|k| (k, lanti_default_app::status(app, k)));
    if g.json {
        let kinds = kinds
            .map(|(k, s)| KindDoc {
                ext: k.ext.to_string(),
                ours: s == Status::Ours,
                app: match s {
                    Status::Ours => Some(brand::NAME.to_string()),
                    Status::Other(n) => Some(n),
                    Status::Nothing => None,
                },
            })
            .collect();
        return print_json(&DefaultAppDoc { schema: schema("lib-default-app"), installed, kinds });
    }
    for (k, s) in kinds {
        line(format!(
            ".{:<5} {}",
            k.ext,
            match &s {
                Status::Ours => brand::NAME,
                Status::Other(n) => n,
                Status::Nothing => "-",
            }
        ))?;
    }
    Ok(())
}

/// A no is an answer, not a failure: what opens each kind is listed after it, as it is. The kinds after
/// this one aren't asked about.
fn said_no(k: &Kind) -> Result<(), Fail> {
    note(format!(".{}: you said no, so nothing more is changed", k.ext));
    Ok(())
}

fn why(k: &Kind, e: &Error) -> Fail {
    let said = format!(".{}: {e}", k.ext);
    match e {
        Error::File { .. } => Fail::io(said),
        Error::System(_) => Fail::unsupported(said),
    }
}

fn change(a: &DefaultAppArgs, app: App) -> Result<(), Fail> {
    if CHOOSES {
        note("Windows lets only you choose: its Default apps is open on this app");
        return lanti_default_app::choose(app).map_err(|e| Fail::unsupported(e.to_string()));
    }
    if cfg!(target_os = "macos") {
        note("macOS may ask you to confirm each change: answer it on the screen (2 minutes each)");
    }
    let state = lanti_files::dirs::app_state_dir(brand::BUNDLE_ID).ok_or_else(|| Fail::io("no home folder to find the app's state folder in"))?;
    let kept = Kept::new(state);
    for k in &a.set {
        if kept.take(app, k).map_err(|e| why(k, &e))? == Answer::Declined {
            return said_no(k);
        }
    }
    for k in &a.unset {
        let answer = kept.give_back(app, k).map_err(|e| why(k, &e))?;
        if answer == Answer::Declined {
            return said_no(k);
        }
        if answer == Answer::Orphan {
            return Err(Fail::unsupported(format!(".{}: no app is known to have had these files before", k.ext)).hint("choose another app for them in the system: Get Info on such a file on macOS, the file's properties on Linux"));
        }
    }
    Ok(())
}
