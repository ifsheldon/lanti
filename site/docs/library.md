# Organising your library

The library has three parts: collections and tags on the left, the list of papers in the middle, and the details of the selected paper on the right.

## Collections {#collections}

Collections are folders, and can be inside one another.

- **Make one:** press + beside “Collections” on the left. To make one inside another, right-click that one and choose “New collection”.
- **Put papers in it:** drag them from the list onto the collection, or cut and paste them.
- **Take papers out:** right-click a paper and choose “Remove from ‘…’”. It stays in the library, just not in this collection.

A name can’t have `/ \ : * ? " < > |` in it, so that the folder works on every system.

## One paper in several collections {#links}

Use a link. Right-click the paper, choose “Add link to”, then a collection. Or hold Alt (Option on a Mac) as you drop the paper on a collection.

A link is the same paper. Whichever collection you open it in, your highlights and changes are there in all of them.

**A copy is different.** It’s another item with a citation key of its own, and from then on the two go separate ways.

Pressing Delete on a link in a collection removes only the link. The paper stays.

## Tags {#tags}

Add and remove tags in the details on the right. Click a tag on the left to see only the papers that have it.

To tag several papers at once, select them and choose “Tags…”. Right-click a tag on the left to rename or delete it in the whole project. Give it the name of another tag and the two become one.

## Search {#search}

Press ⌘F (Ctrl+F on Windows and Linux) and type: the list narrows as you go. It looks at titles, authors, editors, years, venues, publishers, tags and citation keys. With several words, all of them have to match. Case and accents don’t matter.

You can find Chinese papers by pinyin. For 《深度学习综述》, all of these work:

- whole syllables: `shendu xuexi`, `shenduxuexi`
- initials: `sdxx`

Search covers the details of papers, not their text. To look through the text of many PDFs, use [`lanti grep`](/docs/cli/#pdf) on the command line.

## Filters {#filters}

Press the button beside the search field and choose what to filter by: tags, authors, venue, item type, reading status, whether there’s a PDF or annotations, language, publisher, or a range of dates. You can also right-click a column’s heading.

- Tick as many values as you like. The number beside each says how many papers you’d see. Type to find a value in a long list.
- Papers that lack something are under “(empty)”, so you can find those without authors or a venue.
- For tags, choose whether a paper needs any of them or all of them.
- For dates, type a year, a month or a day at either end, such as 2020 to 2023.

What you filter by stays above the list. Press one to change it, or its × to clear it.

## What’s in a paper {#contents}

The icon before a title shows what it is: a journal article, a preprint, a book, a web page and so on. Rest the pointer on it to read the type. A paperclip at the end of a row means there’s a PDF or an EPUB. When it’s faint, the file isn’t on this computer.

Click the arrow before a paper to see its PDFs, notes and other files below it, and the arrow before a PDF to see your annotations in it. Select one to see its details on the right, or double-click it to open it.

## Columns {#columns}

Right-click a column’s heading to:

- choose which columns show, with the less common ones under “More columns”
- fit the width to what’s in it
- filter by what’s in it

Click a heading to sort, and drag it to move the column.

## Details {#details}

Click any field to change it, the abstract too. You type plain text, and Lanti writes the BibTeX. It’s saved as soon as you’re done. Right-click a field’s name to choose which ones show. The reference at the top can be hidden too.

Its files, notes and annotations are listed below the fields. Click an annotation to go to its page.

With several papers selected (Shift-click, or ⌘/Ctrl-click), you can copy their BibTeX, citation keys or bibliography together, export or tag them, or mark them as read.

## Related papers {#related}

Select two or more papers and choose “Relate items”, in the right-click menu or in the details. Each then lists the others under “Related”. Click one to go to it, or its × to take the relation back.

## The same paper twice {#merge}

Select the copies, up to five, then right-click and choose “Merge 2 items…”. They’re shown side by side, with the merged paper on the right. Click a value to use it, or type your own.

Every PDF, note, annotation and tag is kept, and the originals go to the Trash. You have a few seconds to undo. The citation keys you didn’t choose are kept in the `ids` field, where biblatex still finds them.

## Several projects {#projects}

A project is a folder with its own papers and collections. You might keep your general reading in one, and what you use for an article in that article’s own folder.

- **Add one:** choose “Add a project…” in the project menu at the top left, then any folder. If it’s a project already, Lanti uses it. If not, a `refs` folder and a project file are made in it, and your other files are left alone. PDFs already in the folder aren’t added by this: [import them](/docs/add/#folder).
- **Switch:** in the same menu.
- **Move or copy papers:** cut or copy them, switch to the other project and paste. Their details, PDFs and annotations go along. A paper the other project has already isn’t added again.

A link can lead to a paper in another project too. If you then share this project on its own, that paper isn’t in it, and Lanti reminds you.

## Delete {#delete}

Press Delete and the paper leaves the list. You have 6 seconds to undo. After that its whole folder goes to the Trash (the Recycle Bin on Windows), where you can still get it back. If you quit or switch projects, it goes there at once.

Deleting a collection deletes the papers in it too, except those that are also linked in another collection.
