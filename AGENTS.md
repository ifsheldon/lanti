# Agent rules

This repository is a reference manager built on top of a native PDF reader. The reader's workspace
(`reader-*` crates, the desktop app, the CLI) is upstream's and is merged in regularly; the
reference library (`crates/library`, `crates/lookup`, `crates/files`, `crates/library-pdf`, `crates/library-zotero`, `crates/ref-formats`, `crates/state`, `crates/connector`,
`crates/default-app`, `crates/trash`, `crates/skill`, `crates/ref-styles`, `crates/styles`, the `library` folders in both apps), the browser extension (`extension/`, and `apps/safari`, its shell in the macOS app) and the website (`site/`) are ours. `zotero-pins/` holds submodules
of Zotero's repositories at the commits our browser connector is measured against
(`docs/plans/connector.md`): never edited. Only the extension's build needs them (`extension/build.sh`); the app's and the CLI's don't, but
a macOS release does, for it carries the extension.

It ships the desktop app and the CLI for macOS, Linux and Windows, and the app in a browser to try.
There are no phone apps here. `crates/mobile-view` stays because a phone's browser shows it.

The documents live in `docs/`, written in Chinese but for `interaction.md` and the release notes:

- `specs/`: everything that has been decided, a file for each module. `specs/README.md` lists them, by the
  section numbers that comments cite (`spec 7.5`). Read what a change touches before changing how the
  library behaves; code that disagrees with it is a bug in one of the two. A section keeps its number,
  whichever file it is in.
- `plan.md`: directions, the reasons behind the principles, open questions, deferred work.
- `upstream-merges.md`: what each merge of upstream brought, what was decided in it and why, newest first.
- `design/visual.md`: colour, type, spacing, layout.
- `design/interaction.md`: motion, words, errors, how controls behave. It is upstream's
  `DESIGN.md`, moved: a comment that says `DESIGN.md` means this file. Leave those comments be.
- `plans/`: one file for each feature that is planned, or has something left to do or to try. What is
  built moves to `specs/`.
- `dev/rust.md`: how the library's Rust is written, and its non-default lints. Read it before writing
  Rust for the library.
- `dev/review.md`: the kinds of bug that keep coming back, the rule against each and how to look for
  it. Read it before a code review, and before changing what writes files, waits or runs on a thread.
- `dev/release.md`: how a version is released, step by step, and how the update to it is tried first.
- `perf/`: the performance comparison with Zotero: scripts and how to run them.
- `sample-stories/`: the short stories the website's trial shows, one for each language, and what sets them.
  `scripts/site-stories.sh` puts them on the site.

When something is decided, write it into its file in `specs/`. When something is deliberately left for
later, add a line to `plan.md`'s deferred section and remove it when it's done. Bugs people report
and the work a release waits for are GitHub issues. Each thing is written down in one place.

## Rules

- **Core stays portable.** `crates/core`, `crates/ocr`, `crates/export`, the library crate, `crates/ref-formats`, `crates/ref-styles` and `crates/styles` must
  not depend on Rune, winit, wgpu or any UI crate. Platform code goes behind `cfg` and a backend
  trait.
- **UI work follows `docs/design/interaction.md`** for motion, words, errors and how controls
  behave, and `docs/design/visual.md` for colour, type, spacing and layout (it replaces the
  former's theme-colour rule).
- **The app is thin.** `apps/desktop` turns core and library output into Rune views and input
  into their calls. PDF logic and library logic do not live in the app.
- **Headless first.** Everything the app can do must be callable without a UI and reachable from
  the CLI (`apps/cli`, no Rune dependency). CLI conventions (JSON schemas `reader.<name>/<n>`,
  page ranges, exit codes) live in `apps/cli`.
- **No separate technical documentation outside `docs/`.** Explain non-obvious code with
  comments at the code: the why, a non-obvious constraint, a measured trade-off, with the key
  number where it matters.
- **No AI features** in the product: no summarising, no chat, no model calls.
- **Formats may carry a version; bump it, and add handling for older versions, only for breaking
  changes after the first public release.**
- **Speed is the product.** The targets are in the specs (13.1). Measure what a change affects
  and put the numbers in the commit message. No regression without saying so.
- **Measure the app on the graphics card**, in a real window. Numbers drawn on the CPU
  (`READER_GPU=0`, Xvfb, `--snap` without a card) say nothing about use: don't take or write them.
  Check that the card was used: the app falls back to the CPU without a word. `docs/perf/README.md`
  says how on a machine without a screen. Only what draws nothing (the CLI, reading a file) needs none.
- **Rust only.** Native libraries are allowed only behind a backend
  trait, with the reason in a comment where it's used. The one exception in what we ship is the browser
  connector's own files, which are JavaScript like the extension they are laid over
  (`extension/`, spec 7.5).
- **Keep upstream's files small to change.** New code goes in new crates, modules and files where
  it can; an edit to an upstream file is as small as the feature allows. Upstream is merged in
  regularly, and every changed line there is a possible conflict.
  In the desktop app upstream's files reach the library through `apps/desktop/src/library/hooks.rs`
  alone, whose functions are named after upstream's moment; everything else in that folder is private.
- **Toolchain:** `rust-toolchain.toml` pins Rust, never older than Rune's version and newer when
  the library gains from it (`docs/dev/rust.md`); build with rustup's `cargo`
  (`~/.cargo/bin/cargo`), not a system one that ignores the pin.

## Tests

- Tests exist only for (1) a proven security finding: the failing test first, then the fix, and
  the test stays as its guard; (2) the critical paths, end to end through the CLI or ops; for the
  library these are listed in the specs (16); (3) a real bug that shipped or was found, when a
  cheap end-to-end test catches it; (4) the one guard that every command of upstream's CLI is
  either offered or left out on purpose (`apps/cli/src/cmd/library/offered.rs`), so a merge can't
  bring one in unnoticed.
- Nothing else: no unit tests of internals, mocks, golden or snapshot files, timing, motion or
  stress tests, or a test for every case. Verify everything else by building and running the app.
- Agents verify a change by running the app (headless where they can), not by adding tests.
- Every test is cheap: milliseconds, no sleeps or timing races, no network, no big fixtures; the
  whole `cargo test` takes seconds. Anything system-dependent is opt-in by an env var and never
  runs by default.
- Network in tests goes through the library's interfaces and a fake that reads canned replies
  from a local folder.
- `fuzz/` is upstream's: leave it alone. `crates/core`'s tests read `fuzz/regressions`.

## Benchmarks

- One benchmark lives here: Lanti against Zotero, in `docs/perf/` (its scripts, method, pitfalls and
  latest results). The numbers on the website and in the READMEs come from it. Measure again with it,
  and add any new pitfall to its `README.md`.
- It compares like with like: no time an app spends waiting on purpose counts as its speed.
- It is the only exception. No other benchmarks, perf harnesses, A/B scripts, measurement results or
  evaluation tools in this repo, and no mention of where they live.

## Branches and commits

- `darkline` only mirrors upstream's `dev`. Our work is on `lanti`. Upstream's `dev` is merged into `lanti`
  once a day, and before starting a large feature.
- Commits are focused: one change each, with a summary line that says what it does.
- `scripts/left-out.txt` lists what upstream has and we leave out: the phone apps, its own test
  suite, its website, its plans. When a merge stops on one of those files as "deleted by us",
  `git rm` it. After a merge run `scripts/guardrails.sh`: it warns of those that came in without a
  conflict. Look before removing; nothing removes them by itself.
- A merge keeps ours in: the names and versions below, `docs/releases/` (upstream's notes stay out:
  the app would show them as its own), and the workflows. Every new CLI command of upstream's is
  either offered or left out in `offered.rs`.
- What upstream adds comes in, for this is a full PDF reader and editor too, unless it goes against what
  the product is (AI, MCP, quitting with the last tab). Each new thing is fitted to the library: its
  tabs, the shelf, several windows, and attachments, which are never written over
  (`docs/dev/review.md`, 13).
- **Where both sides have the same feature, the better one stays.** Try both on the same files, doing the
  same things: how it is to use, how much it gets right, how fast it is. Who had it first doesn't count.
  - As good as each other: upstream's, which is one less to look after.
  - Upstream's stays: ours is deleted, but for what the library still needs of it.
  - Ours stays: the reason goes into the specs, and the two are compared again when upstream reworks its own.
- Rune isn't raised by itself: it moves when upstream moves it.
- A merge is made on a branch of its own and comes into `lanti` once the tests pass, what it touches has
  been tried in the app, and the speed has been measured on the graphics card. No conflict doesn't mean
  that the two fit together. Its commit message says what was chosen where both sides had something,
  why, and the numbers.
- The last commit of a merge's branch adds the merge to `docs/upstream-merges.md`: upstream's version, and what was
  left out, changed or chosen, each with its reason.

## Naming

The reader is upstream's and keeps upstream's generic names. In its code the product's name
appears only in these places:

1. `apps/desktop/src/brand.rs`: `NAME` (window title, app menu, bundle and package names),
   `BUNDLE_ID` (macOS bundle identifier, Linux app id, and the folder id for config, state and
   caches), `SCHEME` (the app's own links, `lanti:`), and any file name that carries the name (the
   project marker file).
2. The apps' `Cargo.toml`: the packages `lanti-desktop` (its library and binary too), `lanti-cli`
   (its binary, the command, is `lanti`), `lanti-setup` (the Windows setup) and `lanti-safari` (what hands the extension to Safari), and `lanti_desktop` in the desktop's `main.rs`.
3. `README.md` and its Chinese version `README.zh-CN.md`. They say the same: change both.
4. `docs/`.

Everything else of upstream's stays generic and technical: the other crates are `reader-*`, modules and
types say what they are (`Document`, `PageRenderer`, `TextPage`), JSON schemas are
`reader.<name>/<n>`, error codes are plain words, and environment variables use the fixed prefix
`READER_` (`brand::ENV_PREFIX`: `READER_TRACE`, `READER_GPU`). Scripts read the name from
`brand.rs` instead of spelling it.

The library is ours and carries the name:

- its crates are `lanti-*` (`lanti-library`, `lanti-lookup`, `lanti-files`, `lanti-library-pdf`, `lanti-library-zotero`, `lanti-state`, `lanti-connector`, `lanti-default-app`, `lanti-trash`, `lanti-skill`, `lanti-styles`); their folders
  stay unprefixed (`crates/library`), as upstream's are. `ref-formats` and `ref-styles` have no prefix: they
  know nothing of the library, and are for others to use;
- the JSON schemas of its own documents are `lanti.<name>/<n>` (`lanti.lib-list/1`);
- its own environment variables start with `LANTI_` (`LANTI_NET_FAKE`).

What the library shares with upstream keeps upstream's name: the error document
(`reader.error/1`), a PDF's own annotations (`reader.annotations/1`), OCR lines (`reader.ocr/1`),
and the variables upstream reads. File names that carry the name (the marker file) still come
from `brand.rs`, through the library's caller.

**Don't name Adobe's PDF editor** in code, comments, tests, docs, scripts, commit messages or branch
names: say what the behaviour is, or name another app (Preview, Evince, Word) where a precedent matters.
`scripts/guardrails.sh` checks the tree (`vendor/` and binary files aside).

## Release notes

Keep the desktop and CLI versions equal. They are ours (from 0.1.0), as are the `lanti-*` crates';
the `reader-*` crates keep upstream's, and a merge from upstream keeps our two. A prerelease's suffix (`0.1.0-alpha.1`) is on those two alone, and it shares the notes
of the version it leads to. For each version write `docs/releases/<version>.md`:
one `# title`, then up to four `##` sections of one to four `- ` bullets each. Use plain language
for people using the app, no commit dumps or emoji. `scripts/guardrails.sh` caps headings at 60
characters and bullets at 140.

`crates/ref-formats` goes on crates.io, after 0.1.2. From then on its version is its own: raised when it is published, the
minor one for a change to what its pages show (a module marked `#[doc(hidden)]` isn't part of that). The owner publishes it.
`crates/ref-styles` goes there later, by the same rules.

The app shows those notes under "What's new". GitHub's release page shows them too, unless the version
has an announcement, `docs/releases/announcements/<version>.md`: a first release or a big one is told in
prose there, and its `# title` is the release's. `@REPO@`, `@VERSION@` and `@COMMIT@` in it are filled in,
and how to install follows it.
