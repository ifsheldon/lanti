# Lantai

A free, native PDF reader built in Rust on [Rune](https://github.com/anomalyco/rune): fast rendering, tabs, text selection and search, OCR for scans and images, page editing, markup, forms and signatures. Everything it does is also a command (`lantai`), for scripts and agents. No AI features.

## Build

Rust comes from `rust-toolchain.toml`; use rustup's `cargo`. On Linux, linking needs `libxkbcommon-dev` (and X11 needs `libxkbcommon-x11-0` at run time).

```sh
cargo build --release
scripts/fetch-corpus.sh   # optional: test PDFs into corpus/
```

## Run

```sh
target/release/reader-desktop file.pdf other.pdf   # the app; READER_GPU=0 draws with CPU tiles
target/release/lantai info file.pdf --json        # the CLI; lantai --help lists every command
```

## License

This project as a whole is distributed under the [GNU Affero General Public License, version 3](LICENSE) (AGPL-3.0-only). The code that comes from upstream remains available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) from upstream, with both texts kept here; [NOTICE](NOTICE) says which parts are which.
