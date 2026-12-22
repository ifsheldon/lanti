//! The product's name and identifiers: the one place they are spelled. Everything else
//! (window title, app menu, state folders, bundle and package scripts) derives from these. See
//! AGENTS.md before renaming.

/// Display name: window title, app menu, bundle name.
pub const NAME: &str = "Lanti";

/// The display name where the interface is in Simplified or Traditional Chinese: what a person
/// reads there (window title, menus, About, notices, the launcher's and Finder's name). Everything
/// that identifies the app (bundle, package, file and folder names, logs, the CLI) stays `NAME`.
/// `i18n::display_name` picks one for the interface's language.
pub const NAME_ZH_HANS: &str = "兰亭";
pub const NAME_ZH_HANT: &str = "蘭亭";

/// Reverse-DNS identifier: the macOS bundle identifier, the Linux app id (Wayland `app_id`,
/// X11 `WM_CLASS`, the .desktop file and icon names), and the folder id for config, state and
/// caches (`rune::dirs::AppDirs`).
pub const BUNDLE_ID: &str = "reifying.lanti";

/// The file that marks a folder as a project of the reference library (and holds its
/// settings): `lanti-library` takes its name from here.
pub const PROJECT_FILE: &str = "lanti.toml";

/// The app's own links (`lanti://open`), which only open the app: registered by the bundle and the
/// installers.
pub const SCHEME: &str = "lanti";

/// Prefix for environment variables the app reads (`READER_TRACE`): generic, so a rename never
/// touches them.
pub const ENV_PREFIX: &str = "READER";

/// Where About's links go (the updater sends a copy that can't update itself to `WEBSITE`). An
/// empty one has no link. The website's address is provisional.
pub const WEBSITE: &str = "https://lanti.reify.ing";
pub const SOURCE: &str = "https://github.com/ifsheldon/lanti";

/// Who makes it, as About's foot and the start screen name it, and where its wordmark goes:
/// empty `MAKER` shows no maker at all, empty `MAKER_URL` doesn't link it. The same provisional
/// address as the website, for now.
pub const MAKER: &str = "Reifying";
pub const MAKER_URL: &str = "https://lanti.reify.ing";
/// The maker's wordmark: SVG, white paths on a 1639 × 719 view, which About and the start screen
/// draw in the text colour (a drawing of other proportions needs their `MAKER_ASPECT`s). Empty:
/// About names `MAKER` in words, and the start screen shows nothing. There's none yet.
pub const MAKER_WORDMARK: &str = "";

pub fn env_var(suffix: &str) -> String {
    format!("{ENV_PREFIX}_{suffix}")
}
