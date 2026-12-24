# Building the Lanti Connector

This archive has everything the extension is built from. The package comes out in
`target/extension/firefox`, the same as the one submitted.

It is Zotero's connector (https://github.com/zotero/zotero-connectors) with our changes laid over
it. Zotero's sources are in `zotero-pins/`, unchanged; our changes are in `extension/`: whole files in
`overlay/`, smaller changes in `patches/`, the words in `strings/`. The same is public at
https://github.com/ifsheldon/lanti.

On Linux or macOS with Node and npm (tried with Node 26 and npm 11):

```sh
sudo apt-get install -y jq rsync librsvg2-bin patch
bash extension/build.sh
```

`npm ci` in there downloads the build tools from npm, at the versions in
`zotero-pins/zotero-connectors/package-lock.json`. Nothing else is fetched. What the build does:
JSX becomes JavaScript (Babel), files are put in place (gulp), SVG icons become PNG (rsvg-convert),
and the site scripts in `zotero-pins/translators` are copied in without their test pages. Nothing is
minified or obfuscated.

The libraries in `lib/` (React, DOMPurify) come from npm at the locked versions.
