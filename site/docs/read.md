# Reading and annotating

Double-click a paper to open it. What you add is saved right away, and the PDF itself never changes.

## The reading shelf {#shelf}

The shelf is the second tab. It holds the papers you’re reading, with the page you’re on, then new ones you haven’t opened. Each project has a row. Click a paper to go back to where you left off.

![The reading shelf: a row for each project, with the page each paper was left at](/pics/en-shelf-light.webp)

A paper counts as being read once you open it. When you’ve finished, right-click it and choose “Mark as read”, and it leaves the shelf.

## Annotate {#annotate}

Select some text and click “Highlight” in the toolbar. Or pick the tool first, then mark the text.

- **On text:** highlight, underline, squiggly underline, strike-through
- **On the page:** note, drawing, rectangle, ellipse, line, arrow, text box

Click an annotation to change its colour, write a comment or delete it. “Other colour…” lets you mix your own. ⌘Z (Ctrl+Z) undoes.

![A paper open for reading, with a few highlights](/pics/en-read1-light.webp)

“View › Notes” opens a list on the right of every annotation by page, including those agents added. When more than one name is on them, you can show just one.

Annotations are kept beside the paper in `annotation.jsonc`. Its format is described in [The project folder](/docs/files/#annotations).

## Annotations already in a PDF {#own}

What others marked in a PDF shows as usual but can’t be changed. To work on it, press ⇧⌘P (Ctrl+Shift+P) for “All commands” and run “Copy the PDF’s own annotations into the library”.

## Exchange annotations with other PDF software {#exchange}

- **For people:** “File › Export › PDF with annotations…” makes a new PDF with your annotations drawn on its pages. Any reader shows them.
- **For other software:** “File › Export › Annotations (XFDF)…”. XFDF is a standard format for annotations, and many PDF programs can import it.
- **Bringing them in:** “File › Import annotations…”, then an XFDF file or a PDF. You can also drop an `.xfdf` file on a paper.

Annotations you have already are passed by, never doubled, and your own changes are kept.

## Look at a reference without leaving the page {#preview}

Rest the pointer on a citation, or on a link to a figure, table, equation or section, and Lanti shows it right there. A citation shows its entry in the list of references. Click the link to go to it.

This works in PDFs that have such links. If a paper has none, nothing shows.

## Split view and windows {#windows}

- Drag a tab to the left or right side of the page to see two papers side by side.
- To see one paper on both sides, press ⌥⌘N (Alt+Shift+N) and choose “This document”. Right-click a citation or a link to a figure and choose “Open in split view” to see it on the other side.
- Drag a tab out of the window to give it a window of its own. A paper open in two windows shows the same annotations in both. You can also right-click the tab and choose “Move to new window”.
- Tabs can be at the top, bottom, left or right, and the toolbar above or below the page. Right-click an empty part of either to choose.
- With many tabs open, press ⇧⌘A (Ctrl+Shift+O) to search them.

## Page colours {#colours}

“View” in the toolbar changes the colours of paper and text: original, dark, black, snow, sepia, or your own. It’s only for reading. The file stays as it is, and printing and exporting use the original colours.

“View › Reading mode” sets the text again in one column, which is good for narrow windows.

## Scanned papers {#ocr}

When you open a scan, Lanti recognises its text by itself, so that you can select, search and highlight it. This happens entirely on your computer. On Windows and Linux, a 31 MB model is downloaded the first time.

For a paper in your library, the text is kept in the paper’s folder, so it isn’t recognised again, on this computer or on another you sync with.

## Edit PDFs {#edit}

Lanti is a full PDF editor as well: change text, add pictures, sign, fill in forms, redact, crop, add and remove pages.

- **Papers in your library:** click “Edit” in the toolbar. Your changes are saved as a copy, in the paper’s `assets/` folder unless you choose another place. The original PDF doesn’t change.
- **Other PDFs:** edit and save them directly.
