# Sync and backup

Your library is a folder, so sync it the way you sync your other files. Lanti has no sync of its own, and no account.

## With a cloud drive {#cloud}

Put the project folder in iCloud Drive, OneDrive, Dropbox or any other. On your other computer, wait until the files are there, then choose “Add a project…” in the project menu and pick the folder.

If you annotate the same paper on two computers at the same time, most cloud drives keep two versions of the file. Let the sync finish before you switch computers.

## With Git {#git}

Apart from the PDFs and files you add yourself, everything Lanti writes is text. With a line for each annotation and each BibTeX field, you can see at a glance what changed, and merges seldom conflict.

PDFs of papers usually don’t belong in a public repository. Have Git ignore them when you make a project:

```sh
lanti lib init --gitignore
```

If you have a project already, add these lines to `.gitignore`:

```
/refs/**/*.pdf
/refs/**/*.epub
```

Whoever gets the repository can then run the command below. PDFs that came from the web are downloaded again from the same address and checked to be the same files:

```sh
lanti lib fetch
```

PDFs you dragged in yourself have no address, so send those another way.

## Share with others {#share}

Share the folder or the Git repository. Every annotation says who added it, using the name in “Settings › General”. If the project has a [citation style](/docs/styles/#project), everyone’s citations look the same. Lanti has no other features for working together.

## What doesn’t travel {#local}

The page you’re on and what you’ve read are remembered on each computer separately.

## Backup {#backup}

A backup of the project folder is all you need. Lanti is still young, so do keep one.
