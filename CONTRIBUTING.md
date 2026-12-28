# Contributing

Bug reports, ideas and pull requests are welcome, in English or Chinese.

## Reporting a bug

Open an issue with the version, your system, what you did and what happened. If a paper or a
reference file sets it off, say which one; attach it only if you may share it. For a security
problem, see [SECURITY.md](SECURITY.md).

If something is wrong with how a PDF is drawn, searched or edited, it may be the reader's rather
than ours: Lanti is built on top of [Darkline](https://github.com/anomalyco/darkline). Report it
here if you're not sure.

## Changing the code

- Talk first about anything large: open an issue, so nobody's work is wasted.
- [README.md](README.md#build) says how to build, and [AGENTS.md](AGENTS.md) has the rules the code
  follows, for people as much as for agents. What Lanti does and why is in
  [`docs/specs`](docs/specs/README.md), in Chinese; ask in the pull request if a translation of a part
  would help.
- `crates/library`, `crates/lookup`, `crates/files`, `crates/library-pdf`, `crates/library-zotero`,
  `crates/ref-formats`, `crates/state`, `crates/connector`, `crates/default-app`, `crates/trash`,
  `crates/skill`, `crates/ref-styles`, `crates/styles`, the `library` folders of
  both apps, `apps/safari`, `extension/` and `site/` are ours. Most of the rest is Darkline's: a fix there is
  better sent to Darkline, and reaches us with the next merge.
- Before opening a pull request, run:

  ```sh
  bash scripts/guardrails.sh
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

- One change a pull request, and say how you checked it.

## Licence

What you contribute is under the licence of the crate it changes, which its `Cargo.toml` names:
AGPL-3.0-or-later for the library, the desktop app, the CLI, the Windows setup and the Safari shell,
MIT or Apache-2.0 for the crates from Darkline. The browser extension is under the AGPL-3.0, as
Zotero's is (`extension/NOTICE`).
