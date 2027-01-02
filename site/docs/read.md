# Reading and annotating

Double-click a paper to open it. What you add is saved right away, and the PDF itself never changes.

## The reading shelf {#shelf}

The shelf is the second tab. It holds the papers you’re reading, with the page you’re on, then new ones you haven’t opened. Each project has a row, after one for the PDFs that aren’t in any project. Click a paper to go back to where you left off.

![The reading shelf: a row for each project, with the page each paper was left at](/pics/en-shelf-light.webp)

A paper counts as being read once you open it. When you’ve finished, right-click it and choose “Mark as read”, and it leaves the shelf.

## Annotate {#annotate}

Select some text and click “Highlight” in the toolbar. Or pick the tool first, then mark the text.

- **On text:** highlight, underline, squiggly underline, strike-through
- **On the page:** note, drawing, rectangle, ellipse, line, arrow, text box
- **Measuring:** length, perimeter, area, count. If the page is drawn to scale, choose “Set scale…” first

Click an annotation to change its colour, write a comment or delete it. “Other colour…” lets you mix your own. Drag an end of a highlight to take in more text or less, or a corner of a shape to resize it. ⌘Z (Ctrl+Z) undoes.

![A paper open for reading, with one sentence highlighted](/pics/en-read1-light.webp)

“View › Sidebar › Notes” opens a list on the right of every annotation by page, including those agents added. When more than one name is on them, you can show just one.

“View › Sidebar › Markups” shows them as a table below the page, with the values of measurements. You can sort and filter it, mark each one as accepted or rejected, and export it all as CSV or PDF.

Annotations are kept beside the paper in `annotation.jsonc`. Its format is described in [The project folder](/docs/files/#annotations).

## Books {#books}

EPUB books open in the same window, with the same reading shelf, sidebar and search. Click “Aa” in the toolbar to set the size of the text, its typeface and the margins.

You can highlight, underline, strike through and add notes. Your annotations stay with their words when the pages change. “File › Export › PDF with annotations…” saves the book as a PDF with your annotations on its pages.

Drawing and measuring are for PDFs only. Vertical text isn’t supported yet, and a formula is written on one line.

## Annotations already in a PDF {#own}

What others marked in a PDF shows as usual but can’t be changed. To work on it, press ⇧⌘P (Ctrl+Shift+P) for “All commands” and run “Copy the PDF’s own annotations into the library”.

## Exchange annotations with other PDF software {#exchange}

- **For people:** “File › Export › PDF with annotations…” makes a new PDF with your annotations drawn on its pages. Any reader shows them.
- **For other software:** “File › Export › Annotations (XFDF)…”. XFDF is a standard format for annotations, and many PDF programs can import it.
- **Bringing them in:** “File › Import annotations…”, then an XFDF file or a PDF. You can also drop an `.xfdf` file on a paper.

Annotations you have already are passed by, never doubled, and your own changes are kept.

## Look at a reference without leaving the page {#preview}

Rest the pointer on a citation, or on a link to a figure, table, equation or section, and Lanti shows it right there. A citation shows its entry in the list of references. Click the link to go to it.

This works in PDFs and EPUBs that have such links. If a paper has none, nothing shows.

## Split view and windows {#windows}

- Drag a tab to the left or right side of the page to see two papers side by side.
- To see one paper on both sides, press ⌥⌘N (Alt+Shift+N) and choose “This document”. Right-click a citation or a link to a figure and choose “Open in split view” to see it on the other side.
- Drag a tab out of the window to give it a window of its own. A paper open in two windows shows the same annotations in both. You can also right-click the tab and choose “Move to new window”.
- Tabs can be at the top, bottom, left or right, and the toolbar above or below the page. Right-click an empty part of either to choose.
- With many tabs open, press ⇧⌘A (Ctrl+Shift+O) to search them.

## Page colours {#colours}

“View” in the toolbar changes the colours of paper and text: original, dark, black, snow, sepia, or your own. With “Follow app”, pages are dark while the app is. It’s only for reading. The file stays as it is, and printing and exporting use the original colours.

Photos keep their colours on dark pages. To make them dark too, turn off “Keep image colours on dark pages” under “Settings › Reader”.

“View › Reading mode” sets the text again in one column, which is good for narrow windows.

## Scanned papers {#ocr}

When you open a scan, Lanti recognises its text by itself, so that you can select, search and highlight it. This happens entirely on your computer. On Windows and Linux, a 31 MB model is downloaded the first time.

For a paper in your library, the text is kept in the paper’s folder, so it isn’t recognised again, on this computer or on another you sync with.

To choose for yourself when text is recognised, turn off “Automatic text recognition” in Settings and use “Tools › Recognise all pages”. “File › Save searchable PDF…” saves a copy with the text in it, so that other apps can search it too.

## Edit PDFs {#edit}

Lanti is a full PDF editor as well: change text and tables, add pictures, sign, fill in forms, redact, crop, add and remove pages.

- **Papers in your library:** click “Edit” in the toolbar. Your changes are saved as a copy, in the paper’s `assets/` folder unless you choose another place. The original PDF doesn’t change.
- **Other PDFs:** edit and save them directly.
- **A newer version of a PDF:** “Pages › Replace pages…” puts its pages in place of the old ones and keeps what you marked on them.
- **Two versions to compare:** “View › Compare › Overlay with…” lays one over the other. What only the old one has is red, and what only the new one has is blue.
- **Text you can’t see:** “Tools › Inspect › Show hidden text” lists words that are in the file but don’t show on its pages.
