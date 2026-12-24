#!/usr/bin/env python3
"""The site's documentation, made from its Markdown, and the scripts that install the command alone.

  scripts/site-docs.py            write the pages, llms-full.txt and install-cli.sh and .ps1
  scripts/site-docs.py --check    write nothing; fail if any of them isn't what the Markdown says

Each language has an llms.txt, written by hand: its groups and links are the table of contents, and
what it says of a page is that page's description. The pages it names are docs/*.md beside it, served
as they are too. From these come docs/<page>/index.html (start.md is docs/index.html) and
llms-full.txt, which are committed, so the site is still plain files. A page's header and foot are the
download page's. Every link inside the site has to lead somewhere, and every page has to say what is
shown where its link is shared: its own address, and a picture that is there.

The Markdown is a small part of it: headings (`## Title {#id}`), paragraphs of one line, one level of
lists, tables, fenced code, pictures on their own line, bold, code and links.

install-cli.sh and install-cli.ps1 are the release's own install scripts, set to leave out the app
(.github/release/render-install.sh). They are written here because the site serves them.
"""
import html
import os
import pathlib
import re
import subprocess
import sys
import tempfile

SITE = pathlib.Path(__file__).resolve().parent.parent / "site"
WORDS = {
    "": {"lang": "en", "contents": "Contents", "here": "On this page", "previous": "Previous", "next": "Next", "source": "View as Markdown"},
    "zh/": {"lang": "zh-Hans", "contents": "目录", "here": "本页内容", "previous": "上一页", "next": "下一页", "source": "查看 Markdown"},
}
problems = []


def read(path):
    return (SITE / path).read_text(encoding="utf-8")


def contents(root):
    """llms.txt: the site's address, the product's name, and [(group, [(page, title, about)])]."""
    text = read(root + "llms.txt")
    groups = []
    base = None
    for line in text.splitlines():
        if line.startswith("## "):
            groups.append((line[3:], []))
        elif m := re.fullmatch(r"- \[(.+?)\]\((https://[^/]+)/" + root + r"docs/([a-z-]+)\.md\): (.+)", line):
            base = m[2]
            groups[-1][1].append((m[3], m[1], m[4]))
        elif line.startswith("- "):
            sys.exit(f"{root}llms.txt: can't read {line!r}")
    return base, re.match(r"# (.+)", text)[1], groups


def url(root, page):
    return f"/{root}docs/" if page == "start" else f"/{root}docs/{page}/"


def inline(text):
    """Code first, so that nothing inside it is taken for anything else."""
    kept = []

    def keep(s):
        kept.append(s)
        return f"\0{len(kept) - 1}\0"

    text = re.sub(r"`([^`]+)`", lambda m: keep(f"<code>{html.escape(m[1], False)}</code>"), text)
    text = html.escape(text, False)
    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: f'<a href="{m[2]}">{m[1]}</a>', text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    # Markdown wants the space there; after a Chinese full stop or colon it would be a gap.
    text = re.sub(r"([。：]</b>) ", r"\1", text)
    # A link's text can hold code, so what was kept can be inside what was kept.
    while "\0" in text:
        text = re.sub(r"\0(\d+)\0", lambda m: kept[int(m[1])], text)
    return text


def picture(alt, src):
    dark = src.replace("-light.", "-dark.")
    data = (SITE / src.lstrip("/")).read_bytes()
    if data[12:16] != b"VP8 ":
        sys.exit(f"{src}: not a plain WebP picture")
    w, h = (int.from_bytes(data[i : i + 2], "little") & 0x3FFF for i in (26, 28))
    return (
        f'<picture class="shot"><source media="(prefers-color-scheme: dark)" srcset="{dark}">'
        f'<img src="{src}" alt="{html.escape(alt)}" width="{w}" height="{h}" loading="lazy"></picture>'
    )


def table(lines):
    rows = [[c.strip() for c in re.split(r"(?<!\\)\|", l.strip().strip("|"))] for l in lines]
    right = [c.endswith(":") for c in rows[1]]
    cell = lambda tag, c, i: f"<{tag}{' class=\"n\"' if right[i] else ''}>{inline(c)}</{tag}>"
    row = lambda tag, r: "<tr>" + "".join(cell(tag, c, i) for i, c in enumerate(r)) + "</tr>"
    return '<div class="table"><table>\n<thead>' + row("th", rows[0]) + "</thead>\n<tbody>\n" + "\n".join(row("td", r) for r in rows[2:]) + "\n</tbody></table></div>"


def body(name, text):
    """The page's title, its sections [(id, title)] and its HTML."""
    lines = text.splitlines()
    title = re.fullmatch(r"# (.+)", lines[0])[1]
    out, sections, i, first = [f"<h1>{inline(title)}</h1>"], [], 1, True
    while i < len(lines):
        line = lines[i]
        if not line:
            i += 1
        elif line.startswith("```"):
            end = lines.index("```", i + 1)
            # The commands to run have a button that copies them (copy.js)
            run = ' class="run"' if line in ("```sh", "```powershell") else ""
            out.append(f"<pre{run}><code>" + html.escape("\n".join(lines[i + 1 : end]), False) + "</code></pre>")
            i = end + 1
        elif m := re.fullmatch(r"## (.+) \{#([a-z0-9-]+)\}", line):
            sections.append((m[2], m[1]))
            out.append(f'<h2 id="{m[2]}"><a href="#{m[2]}">{inline(m[1])}</a></h2>')
            i += 1
        elif line.startswith("#"):
            sys.exit(f"{name}: a heading needs an id: {line}")
        elif m := re.fullmatch(r"!\[(.+)\]\((.+)\)", line):
            out.append(picture(m[1], m[2]))
            i += 1
        elif line.startswith("|"):
            end = next((j for j in range(i, len(lines)) if not lines[j].startswith("|")), len(lines))
            out.append(table(lines[i:end]))
            i = end
        elif m := re.match(r"- |\d+\. ", line):
            mark = r"- " if m[0] == "- " else r"\d+\. "
            tag, items = ("ul" if m[0] == "- " else "ol"), []
            while i < len(lines) and (m := re.match(mark, lines[i])):
                items.append(f"<li>{inline(lines[i][m.end():])}</li>")
                i += 1
            out.append(f"<{tag}>\n" + "\n".join(items) + f"\n</{tag}>")
        else:
            out.append(f'<p class="line">{inline(line)}</p>' if first else f"<p>{inline(line)}</p>")
            i += 1
        first = first and len(out) == 1
    return title, sections, "\n".join(out)


def frame(root, base, name, title, about, page, other):
    """The download page around another main part: its head, header and foot."""
    whole = read(root + "download/index.html")

    def swap(pattern, to, text):
        text, n = re.subn(pattern, lambda _: to, text, flags=re.S)
        if n != 1:
            sys.exit(f"{root}download/index.html: {pattern!r} found {n} times, not once")
        return text

    mine, theirs = url(root, page), url(other, page)
    # A sentence of its own here, where llms.txt has it after the title.
    about = about.replace("`", "")
    about = html.escape(about if about.startswith(name.lower()) else about[0].upper() + about[1:])
    whole = swap(r"<title>.*?</title>", f"<title>{html.escape(title)} · {name}</title>", whole)
    whole = swap(r'(?<=<meta name="description" content=")[^"]*', about, whole)
    whole = swap(r'(?<=<meta property="og:title" content=")[^"]*', html.escape(title), whole)
    whole = swap(r'(?<=<meta property="og:description" content=")[^"]*', about, whole)
    whole = swap(r'(?<=<meta property="og:url" content=")[^"]*', base + mine, whole)
    whole = swap(r'<link rel="alternate" hreflang="([^"]+)" href="[^"]*">',
                 f'<link rel="alternate" hreflang="{WORDS[other]["lang"]}" href="{theirs}">\n'
                 f'<link rel="alternate" type="text/markdown" href="/{root}docs/{page}.md">', whole)
    whole = swap(r'<a href="[^"]*" lang="([^"]+)">', f'<a href="{theirs}" lang="{WORDS[other]["lang"]}">', whole)
    before, rest = whole.split("<main", 1)
    return before, rest.split("</main>", 1)[1], mine


def build(root, other):
    words = WORDS[root]
    base, name, groups = contents(root)
    pages = [p for _, ps in groups for p in ps]
    made = {}
    known = {}
    full = [read(root + "llms.txt").split("\n## ")[0].rstrip()]
    # The line that points here is no use in here.
    full[0] = "\n\n".join(p for p in full[0].split("\n\n") if "llms-full.txt" not in p)

    written = {p.stem for p in (SITE / root / "docs").glob("*.md")}
    if written != {p for p, _, _ in pages}:
        problems.append(f"{root}llms.txt and {root}docs/*.md don't name the same pages: {written ^ {p for p, _, _ in pages}}")
    for n, (page, listed, about) in enumerate(pages):
        text = read(f"{root}docs/{page}.md")
        title, sections, main = body(f"{root}docs/{page}.md", text)
        if title != listed:
            problems.append(f"{root}docs/{page}.md is called {title!r}, and {listed!r} in llms.txt")
        before, after, mine = frame(root, base, name, title, about, page, other)
        known[mine] = {i for i, _ in sections}

        toc = []
        for group, entries in groups:
            links = "\n".join(f'<li><a href="{url(root, p)}"{" aria-current=\"page\"" if p == page else ""}>{t}</a></li>' for p, t, _ in entries)
            toc.append(f"<p>{group}</p>\n<ul>\n{links}\n</ul>")
        here = "\n".join(f'<li><a href="#{i}">{inline(t)}</a></li>' for i, t in sections)
        step = lambda at, cls: f'<a class="{cls}" href="{url(root, pages[at][0])}"><small>{words[cls]}</small>{pages[at][1]}</a>' if 0 <= at < len(pages) else ""
        made[mine.strip("/") + "/index.html"] = (
            f'{before}<main class="wrap docs">\n'
            # Beside the text on a wide screen; folded above it, behind a button, on a narrow one.
            f'<div class="toc"><input type="checkbox" id="toc"><label for="toc">{words["contents"]}</label>\n<nav aria-label="{words["contents"]}">\n' + "\n".join(toc) + "\n</nav></div>\n"
            f"<article>\n{main}\n"
            f'<div class="steps">{step(n - 1, "previous")}{step(n + 1, "next")}</div>\n</article>\n'
            f'<aside><nav aria-label="{words["here"]}"><p>{words["here"]}</p>\n<ul>\n{here}\n</ul>\n'
            f'<a class="source" href="/{root}docs/{page}.md">{words["source"]}</a></nav></aside>\n'
            f"</main>{after}"
        )
        # One document out of many: each page's headings one level down, links with the address.
        fence, part = False, []
        for line in text.rstrip().splitlines():
            fence ^= line.startswith("```")
            if not fence and line.startswith("#"):
                line = "#" + re.sub(r" \{#[a-z0-9-]+\}$", "", line)
            if not fence and line.startswith("!["):
                continue
            part.append(line if fence else re.sub(r"\]\(/", f"]({base}/", line))
        full.append(re.sub(r"\n{3,}", "\n\n", "\n".join(part)))
    made[root + "llms-full.txt"] = "\n\n".join(full) + "\n"
    return made, known


def check_links(made, known, base):
    """Links within the site, in every page: to a page that is there, and a section it has."""
    texts = {**{str(p.relative_to(SITE)): p.read_text(encoding="utf-8") for p in SITE.rglob("*.html")}, **made}
    for path, text in texts.items():
        if not path.endswith(".html"):
            continue
        shared = dict(re.findall(r'<meta property="og:([a-z:]+)" content="([^"]*)">', text))
        if shared.get("url") != f"{base}/{path.removesuffix('index.html')}":
            problems.append(f"{path}: og:url isn't its address")
        if not (SITE / shared.get("image", "none").removeprefix(base + "/")).is_file():
            problems.append(f"{path}: og:image isn't there")
        for link in re.findall(r'<a [^>]*?href="([/#][^"]*)"', text):
            page, _, at = link.partition("#")
            page = page or "/" + path.removesuffix("index.html")
            if page.startswith("/try/"):
                continue  # made when the site is deployed
            file = (page.strip("/") + "/index.html").lstrip("/") if page.endswith("/") else page.strip("/")
            if file not in texts and not (SITE / file).is_file():
                problems.append(f"{path}: {link} leads nowhere")
            elif at and at not in known.get(page, ()) and f'id="{at}"' not in texts.get(file, ""):
                problems.append(f"{path}: {link}: no such section")


def install_scripts():
    render = SITE.parent / ".github/release/render-install.sh"
    brand = (SITE.parent / "apps/desktop/src/brand.rs").read_text(encoding="utf-8")
    repo = re.search(r'const SOURCE: &str = "https://github\.com/([^"]+)"', brand)[1]
    made = {}
    with tempfile.TemporaryDirectory() as tmp:
        for name in ("install-cli.sh", "install-cli.ps1"):
            out = pathlib.Path(tmp) / name
            subprocess.run(["bash", render, out], check=True, env={**os.environ, "GITHUB_REPOSITORY": repo})
            made[name] = out.read_text(encoding="utf-8")
    return made


def main():
    check = sys.argv[1:] == ["--check"]
    if sys.argv[1:] and not check:
        sys.exit(__doc__)
    made, known = {}, {}
    for root, other in (("", "zh/"), ("zh/", "")):
        m, k = build(root, other)
        made |= m
        known |= k
    check_links(made, known, contents("")[0])
    # A page that is no longer in the contents.
    for old in [*SITE.glob("docs/**/index.html"), *SITE.glob("zh/docs/**/index.html")]:
        if str(old.relative_to(SITE)) not in made:
            problems.append(f"{old.relative_to(SITE)} has no Markdown: delete it")
    made |= install_scripts()
    for path, text in made.items():
        file = SITE / path
        if check:
            if not file.is_file() or file.read_text(encoding="utf-8") != text:
                problems.append(f"{path} isn't what it is made from: run scripts/site-docs.py")
        else:
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8", newline="\n")
    if problems:
        sys.exit("\n".join(problems))
    print(f"{len(made)} files " + ("are right" if check else "written"))


main()
