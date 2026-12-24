# Privacy and network

Your papers, annotations and notes stay on your own computer. There’s no account, and Lanti collects no usage data.

## When Lanti goes online {#network}

| When | What is sent | To |
|---|---|---|
| You add a PDF that Lanti can’t identify by itself: dragged in, from its address, or saved in the browser | Its file name, its built-in details, and the text and layout of its first 5 pages | Zotero’s recognition service |
| You add a paper by DOI, arXiv ID or ISBN, or a PDF was identified | That identifier | doi.org, arXiv or library catalogues |
| You add a paper from arXiv or from an address | A request for the PDF | The site that has it |
| Once a day, to look for a new version | The version you have | GitHub |
| You first recognise text in a scan (Windows and Linux) | A request for the recognition model, nothing of your file | Darkline’s server |

PDFs from arXiv have their number printed on the first page. That number is enough, so nothing of their contents is sent. Recognising text in scans happens entirely on your computer.

## Turn it off {#switches}

There are four switches under “Settings › General”, in “Network”:

- **Recognise dropped PDFs automatically.** This goes for PDFs from an address or the browser too. When it’s off, papers that can’t be identified on your computer are marked “To be completed”, for you to fill in.
- **Look up bibliographic data.** When it’s off, a paper added by its identifier has just that.
- **Download papers’ PDFs.** When it’s off, you drag in the PDFs yourself. If you paste a PDF’s address, it’s still downloaded.
- **Check for updates automatically.** When it’s off, only when you choose “Check for updates”.

A new version is downloaded by itself and installed when you quit. To be asked first, turn off “Download updates automatically” under “Updates”.

A version you built yourself doesn’t look for updates and doesn’t have the last one.

## The command line {#cli}

These switches don’t apply to `lanti` commands that you or an agent run. The ones that go online are mainly `lib add`, `lib complete`, `lib fetch` and `update`.

## The browser extension {#extension}

When you click its button, the extension reads the page and hands the result to Lanti on the same computer. It visits doi.org, arXiv or library catalogues to look up the paper. It saves nothing to Zotero’s servers.

Only programs on your computer can reach the port Lanti listens on. Web pages can’t use it.

## Agents {#agents}

Lanti calls no AI models. If you have an agent read a paper, whether its contents go to the agent’s provider depends on that agent.

## This website {#site}

It has no analytics and loads no fonts or scripts from elsewhere. The online trial downloads a sample paper from arXiv.
