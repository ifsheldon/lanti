# Citation styles

A citation style decides how your citations and bibliography look: APA, IEEE, Nature, GB/T 7714, or the one your journal asks for. Lanti comes with more than 11,000 of them. There’s nothing to install, and they work offline.

## Find a style {#find}

Where you choose a style, type part of its name, such as `JAMA`, `7714` or `nature`. The papers you’ve selected appear in that style straight away, both in the text and in the bibliography, so you can see whether it’s the one you want.

You can also narrow the list by how a style cites (author and year, numbers, footnotes) and by subject. Many journals use the same style as another, and the list says which. Choose the language at the bottom, unless the style has one of its own.

On the command line:

```sh
lanti lib style search jama
```

The first word of each line is the style’s id. That’s what you give to `--style`.

## Make a bibliography {#bibliography}

Right-click the papers you’ve selected, or a collection, and create a bibliography. You can make one of the whole project too. You see all of it before you copy it, print it, or save it as RTF, HTML or Markdown. Word and LibreOffice open RTF. A paper without a year is marked, and a click lets you fill it in.

For a quick copy, select the papers and press ⇧⌘C (Ctrl+Shift+C) for the bibliography or ⌥⌘C (Alt+Shift+C) for the citation, then paste it where you’re writing. The italics come along. Set the style you usually use in the settings.

What you’ve pasted doesn’t change by itself. If you cite another paper later, copy the bibliography again.

The command line does it too:

```sh
lanti lib cite --bibliography --style ieee -o references.rtf
lanti lib cite vaswani2017attention --style apa --locator "p. 5"
```

The first command writes the whole project’s bibliography to a file. The second prints `(Vaswani et al., 2017, p. 5)`. [Command line](/docs/cli/#cite) has the rest.

## One style for a project {#project}

Choose a style while you make a bibliography, and tick “Always use it for this project” below the preview. Everyone who works on the project then gets the same citations. Beside the box is the line that goes into `lanti.toml`, in the project folder:

```toml
style = "ieee"
```

You can undo it, or untick the box later.

A style you added yourself goes into the project too, as a file, because the others don’t have it. For a style that comes with Lanti there’s a second box, “Put the style’s file in the project too”. Tick it, and `lanti.toml` names the file, such as `ieee.csl`. The style then stays as it is now, even when a newer Lanti brings a newer one.

On the command line:

```sh
lanti lib style set ieee
lanti lib style set apa --locale en-GB
lanti lib style unset
```

`--locale` is the language. `--copy` puts the style’s file in the project too, and `--dry-run` only shows what would change.

You can also write it into `lanti.toml` yourself: `style` is a style’s id, or a `.csl` file in the project folder, and `locale` is the language. `lanti lib check` tells you when the project’s style can’t be used, or when only you have it.

## GB/T 7714 in Chinese and English {#gbt7714}

Search for `7714` and choose a style marked “双语” (bilingual). There’s the 2025 edition and the 2015 one, each with numbers, author and year, or notes. Chinese works then get “等”, and English ones “et al.”:

```text
[1] Vaswani A，Shazeer N，Parmar N，et al. Attention Is All You Need[J]. Advances in Neural Information Processing Systems，2017，30：5998-6008.
[2] 张三，李四，王五，等. 深度学习综述[J]. 计算机学报，2020，43（1）：1-20.
```

Lanti tells the language from the title.

## Add your own style {#own}

If your journal or university gives you a `.csl` file, drop it on the window where you choose a style, or add it at the foot of the list. If something in the file is wrong, Lanti says what and on which line.

The command line takes a file or a web address:

```sh
lanti lib style add my-journal.csl
```

A style with the same id replaces the one you added before. `lanti lib style list` shows the ones you’ve added. Styles in the old format, from before 2010, can’t be used.

## Change a style {#change}

A `.csl` file is plain text, so you can change it in any text editor, or ask your agent to. Start from a style close to the one you need: they’re all on GitHub, from [the CSL project](https://github.com/citation-style-language/styles) and [the Chinese Zotero community](https://github.com/zotero-chinese/styles). Save it under another name and change its `<title>` and `<id>`, so that you keep the original too. [The CSL documentation](https://docs.citationstyles.org) explains what goes in the file.

After each change, check the file and look at the result:

```sh
lanti lib style check my-journal.csl
lanti lib cite --bibliography --style ./my-journal.csl
```

`check` gives every mistake with its line:

```text
my-journal.csl:7: there is no variable titel; is it title?
```

When it’s right, add it to Lanti, or keep it in the project folder and name it in `lanti.toml`.

## Who makes the styles {#authors}

The styles are the work of [the Citation Style Language project](https://citationstyles.org) and the Chinese Zotero community. Their many authors share them under the [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) licence. Thank you to all of them.

The short forms of journal names come from MEDLINE’s list of journals and from the List of Title Word Abbreviations, which [the ISSN International Centre](https://www.issn.org) maintains. Our thanks to both.
