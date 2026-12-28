# Questions

## Is there an installer? {#download}

Yes, for macOS, Windows and Linux, on the [download page](/download/). [Get started](/docs/#install) says how to install it.

## Does it cost anything? {#free}

No. Lanti is open source under AGPL-3.0, and every feature is free.

## A paper wasn’t recognised. What now? {#not-recognised}

It’s marked “To be completed”. The quickest way is to find the paper’s DOI, type it into the item’s DOI field and click “Try again”. For a paper on arXiv, put its address in the URL field. You can also fill in the details yourself.

## What does “Unlocated” mean on an annotation? {#unlocated}

After a PDF is replaced, Lanti looks for the marked text again. If the text is gone, or is there more than once, it doesn’t guess and marks the annotation “Unlocated”. It’s no longer drawn on the page, but it’s still in the list of annotations.

## Why does it say the attachment isn’t on this computer? {#missing}

The details and annotations came over and the PDF didn’t, usually because PDFs aren’t in Git. Those from the web come back with `lanti lib fetch`. Copy those you dragged in yourself from the other computer.

## Can I move or rename things in the file manager? {#move}

You can move a paper’s folder into another collection, but links to it will break. Don’t change a citation key by renaming the folder. The safest way is to do both in the app, or with `lanti lib move` and `lanti lib rename`.

## Can I search the text of my papers? {#full-text}

The library’s search box covers only their details. With a paper open, you can search inside it. To search many papers, run `lanti grep "words" "refs/**/*.pdf"` in the project folder.

## Can I cite in Word? {#word}

Yes, by pasting. Select the papers, copy their citation or bibliography in the style you need, and paste it. There’s no plugin for Word, LibreOffice or Google Docs, so what you’ve pasted doesn’t change by itself. [Citation styles](/docs/styles/#bibliography) says how to do it. For LaTeX, Typst and Markdown, see [Citing](/docs/cite/#write).

## Is there a phone app? {#mobile}

No. Since the library is an ordinary folder, you can open the PDFs in your cloud drive with another app on your phone. You won’t see your annotations there unless you [export a PDF with them](/docs/read/#exchange).

## Can I use it alongside Zotero? {#with-zotero}

Yes. Importing from Zotero changes nothing in it, and the two apps and their browser extensions don’t get in each other’s way. They don’t sync with each other, though.

## What if I want to leave? {#leave}

There’s nothing to get out: your papers and their details are already PDFs and BibTeX in your own folder. For another reference manager, export one `.bib`.

## Where do I report a problem? {#report}

[On GitHub](https://github.com/ifsheldon/lanti/issues). The log often shows what went wrong: “Settings › Troubleshooting” says where the file is. Look through it before you share it, since it can contain file names. It keeps the last 3 days, which you can change there.
