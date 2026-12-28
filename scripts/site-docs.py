#!/usr/bin/env python3
"""The site's pages, made in every language, and the scripts that install the command alone.

  scripts/site-docs.py            write the pages, llms-full.txt and install-cli.sh and .ps1, and in
                                  style.css the marks of the fonts and pictures it names
  scripts/site-docs.py --check    write nothing; fail if any of them isn't what it is made from

What is written by hand:

- scripts/site/home.html and download.html: the home and download pages, for every language. head,
  nav and foot are the parts of every page, docs.html what is around the documentation.
- scripts/site/<language>.json: the words of those pages, as HTML. English has every one; the others
  the same ones.
- llms.txt of each language: its groups and links are the documentation's table of contents, and what
  it says of a page is that page's description.
- docs/*.md beside it: the documentation, served as it is too.

- story/story.pdf, .bib and cover.jpg of each language: the short story in the trial's library
  (scripts/site-stories.sh). Its page, scripts/site/story.html, is the address to share it by: it opens
  the trial on the story, and says what the story is where the link is shown.

From these come index.html, download/index.html, story/index.html, docs/<page>/index.html (start.md is docs/index.html)
and llms-full.txt, which are committed, so the site is still plain files. The version on the download
page is the last that was made public, `published` in the desktop app's Cargo.toml: the app's own is ahead
of it until its release is out, and the site can be deployed at any time. Every language has the same pages,
sections, commands and links as English. Every link inside the site has to lead somewhere, and every
page has to say what is shown where its link is shared: its own address, and a picture that is there.

The Markdown is a small part of it: headings (`## Title {#id}`), paragraphs of one line, one level of
lists, tables, fenced code, pictures on their own line, bold, code and links.

install-cli.sh and install-cli.ps1 are the release's own install scripts, set to leave out the app
(.github/release/render-install.sh). They are written here because the site serves them.
"""
import hashlib
import html
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import tomllib

SITE = pathlib.Path(__file__).resolve().parent.parent / "site"
PARTS = SITE.parent / "scripts/site"
BRAND = (SITE.parent / "apps/desktop/src/brand.rs").read_text(encoding="utf-8")
BASE = re.search(r'const WEBSITE: &str = "([^"]+)"', BRAND)[1]
# Every language the app has, by the names it gives them: the tag, its name, the locale that sites
# showing a link know it by, and its folder.
LANGUAGES = [
    ("en", "English", "en_US", ""),
    ("ar", "العربية", "ar_AR", "ar/"),
    ("de", "Deutsch", "de_DE", "de/"),
    ("es", "Español", "es_ES", "es/"),
    ("fr", "Français", "fr_FR", "fr/"),
    ("hi", "हिन्दी", "hi_IN", "hi/"),
    ("id", "Bahasa Indonesia", "id_ID", "id/"),
    ("it", "Italiano", "it_IT", "it/"),
    ("ja", "日本語", "ja_JP", "ja/"),
    ("ko", "한국어", "ko_KR", "ko/"),
    ("pt-BR", "Português (Brasil)", "pt_BR", "pt-br/"),
    ("ru", "Русский", "ru_RU", "ru/"),
    ("tr", "Türkçe", "tr_TR", "tr/"),
    ("zh-Hans", "简体中文", "zh_CN", "zh/"),
    ("zh-Hant", "繁體中文", "zh_TW", "zh-hant/"),
]
problems = []


def read(path):
    return (SITE / path).read_text(encoding="utf-8")


def contents(root):
    """llms.txt: [(group, [(page, title, about)])]."""
    text = read(root + "llms.txt")
    groups = []
    for line in text.splitlines():
        if line.startswith("## "):
            groups.append((line[3:], []))
        elif m := re.fullmatch(r"- \[(.+?)\]\(" + BASE + "/" + root + r"docs/([a-z-]+)\.md\)[:：] ?(.+)", line):
            groups[-1][1].append((m[2], m[1], m[3]))
        elif line.startswith("- "):
            sys.exit(f"{root}llms.txt: can't read {line!r}")
    return groups


def url(root, page):
    return f"/{root}docs/" if page == "start" else f"/{root}docs/{page}/"


def inline(text):
    """Code first, so that nothing inside it is taken for anything else."""
    kept = []

    def keep(s):
        kept.append(s)
        return f"\0{len(kept) - 1}\0"

    # An option stays in one piece (`span`): a line may end after either of the hyphens in `--style`.
    options = lambda code: re.sub(r"(?<!\S)-\S+", r"<span>\g<0></span>", html.escape(code, False))
    text = re.sub(r"`([^`]+)`", lambda m: keep(f"<code>{options(m[1])}</code>"), text)
    text = html.escape(text, False)
    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: f'<a href="{m[2]}">{m[1]}</a>', text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    # Markdown wants the space there; after a Chinese full stop or colon it would be a gap.
    text = re.sub(r"([。：]</b>) ", r"\1", text)
    # Spaces no line may end at: inside French quotation marks and before the marks French sets one
    # before, before the "…" of a German menu item, before a dash.
    text = re.sub("(?<=«) | (?=[»:…—])", "\u00a0", text)
    text = re.sub(" (?=[;?!])", "\u202f", text)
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


def fill(part, words):
    """A part of a page with its words in place: `{{>nav}}` is another part, `{{word}}` a word as it
    is, `{{word|attr}}` one in an attribute."""
    text = (PARTS / f"{part}.html").read_text(encoding="utf-8")
    text = re.sub(r"\{\{>([a-z]+)\}\}", lambda m: fill(m[1], words), text)
    # Words may be written with an entity, for a space that never breaks.
    attr = lambda t: html.escape(html.unescape(t))
    return re.sub(r"\{\{([a-z_0-9]+)(\|attr)?\}\}", lambda m: attr(words[m[1]]) if m[2] else words[m[1]], text)


def marked(text):
    """Every file of the site's that a page or its style names, with a mark of what is in it
    (`/style.css?v=1a2b3c4d`): the browser keeps it for good under that address (site/vercel.json), and
    a page is drawn without asking for it again. A changed file has another address."""
    mark = lambda m: f"{m[1]}?v={hashlib.sha256((SITE / m[1][1:]).read_bytes()).hexdigest()[:8]}"
    return re.sub(r'(?<=["(])(/(?:fonts|pics)/[\w.-]+|/[a-z]+\.(?:css|js))(?:\?v=\w+)?(?=[")])', mark, text)


def fonts(tag, page):
    """The font files a page has letters of, asked for as it starts to be read. Otherwise the browser asks
    once it lays the text out, draws it without them, and every word moves a little when they come."""
    seen = re.sub(r'<ul id="languages".*?</ul>|<svg.*?</svg>|<script.*?</script>', "", page.split("<body>")[1], flags=re.S)
    bold = "".join(m[2] for m in re.finditer(r"<(h1|h2|b|th)\b[^>]*>(.*?)</\1>", seen, re.S))
    files = ["Inter-Regular", "Inter-SemiBold"]
    if tag in ("zh-Hans", "zh-Hant", "ja", "ko"):
        files += ["NotoSansSC-ellipsis"] if "…" in seen else []
    else:
        spans = re.search(r"Inter-more-Regular[^}]*unicode-range: ([^;]+);", read("style.css"))[1]
        more = re.compile("[" + "".join("-".join(chr(int(e, 16)) for e in s.strip()[2:].split("-")) for s in spans.split(",")) + "]")
        files += [f"Inter-more-{weight}" for weight, text in (("Regular", seen), ("SemiBold", bold)) if more.search(re.sub(r"<[^>]*>", "", text))]
    return "\n".join(f'<link rel="preload" href="/fonts/{f}.woff2" as="font" type="font/woff2" crossorigin>' for f in files)


def frame(tag, words, path, title, about, more=""):
    """What the parts around a page say: `path` is its address under its language's folder."""
    _, _, locale, root = next(l for l in LANGUAGES if l[0] == tag)
    other = lambda to: f"/{to}{path}"
    alternates = [f'<link rel="alternate" hreflang="{t}" href="{BASE}{other(r)}">' for t, _, _, r in LANGUAGES]
    alternates.append(f'<link rel="alternate" hreflang="x-default" href="{BASE}/{path}">')
    here = lambda t: ' aria-current="true"' if t == tag else ""
    return words | {
        "tag": tag,
        "dir": ' dir="rtl"' if tag == "ar" else "",
        "locale": locale,
        "root": f"/{root}",
        "base": BASE,
        "address": other(root),
        "page_title": title,
        "share_title": title.removesuffix(f" · {words['name']}"),
        "page_about": html.escape(html.unescape(about)),
        "alternates": "\n".join(alternates) + more,
        "language_links": "\n".join(f'<li><a href="{other(r)}" lang="{t}" hreflang="{t}"{here(t)}>{n}</a></li>' for t, n, _, r in LANGUAGES),
        # The app's name is drawn in Chinese and in Latin letters, and its pictures are in those two.
        "logo": (PARTS / ("logo-zh.svg" if tag == "zh-Hans" else "logo-latin.svg")).read_text(encoding="utf-8").strip(),
        "pics": "zh" if tag == "zh-Hans" else "en",
        "share_picture": "share-zh.png" if tag == "zh-Hans" else "share-en.png",
        "fonts": "{{fonts}}",  # which ones, the whole page says
    }


def story(tag, words):
    """The page a story is shared by: what it says is from the story's entry."""
    _, _, locale, root = next(l for l in LANGUAGES if l[0] == tag)
    bib = read(f"{root}story/story.bib")
    field = lambda name: re.sub(r"[{}]", "", re.search(rf"^\s*{name} = \{{(.*)\}},?$", bib, re.M)[1])
    trial = json.loads((PARTS / "try.json").read_text(encoding="utf-8"))[tag]
    around = {"tag": tag, "dir": ' dir="rtl"' if tag == "ar" else "", "locale": locale, "root": f"/{root}", "base": BASE}
    return fill("story", around | {"name": words["name"], "title": field("title"), "abstract": field("abstract"), "pdf": trial["pdf"]})


def words_of(tag, root):
    read_words = lambda t: json.loads((PARTS / f"{t}.json").read_text(encoding="utf-8"))
    words, english = read_words(tag), read_words("en")
    if words.keys() != english.keys():
        sys.exit(f"scripts/site/{tag}.json and en.json don't have the same words: {sorted(words.keys() ^ english.keys())}")
    app = tomllib.loads((SITE.parent / "apps/desktop/Cargo.toml").read_text(encoding="utf-8"))
    # `wbr`: on a phone the address goes on after a slash, not within a word.
    puts = {"version": app["package"]["metadata"]["release"]["published"], "start": f"{BASE}/<wbr>{root}docs/<wbr>start.md"}
    return {k: re.sub(r"\{(version|start)\}", lambda m: puts[m[1]], w) for k, w in words.items()} | {"version": puts["version"]}


def outline(root, page):
    """What a page has in every language: its sections, how many blocks of code, table rows and
    pictures, and where its links lead."""
    text = read(f"{root}docs/{page}.md")
    prose = re.sub(r"^```.*?^```$", "", text, flags=re.S | re.M)
    links = sorted(l.replace(f"/{root}", "/", 1) if root else l for l in re.findall(r"(?<!!)\[[^\]]+\]\(([^)\s]+)\)", prose))
    return {
        "sections": re.findall(r"^## .+ \{#([a-z0-9-]+)\}$", prose, re.M),
        "blocks of code": len(re.findall(r"^```\w", text, re.M)),
        "table rows": len(re.findall(r"^\|", prose, re.M)),
        "pictures": len(re.findall(r"^!\[", prose, re.M)),
        "links": links,
    }


def build(tag, root):
    words = words_of(tag, root)
    name = words["name"]
    made = {
        f"{root}index.html": fill("home", frame(tag, words, "", words["title"], words["about"])),
        f"{root}download/index.html": fill("download", frame(tag, words, "download/", words["download_title"], words["download_about"])),
        f"{root}story/index.html": story(tag, words),
    }
    groups = contents(root)
    pages = [p for _, ps in groups for p in ps]
    known = {}
    full = [read(root + "llms.txt").split("\n## ")[0].rstrip()]
    # The line that points here is no use in here.
    full[0] = "\n\n".join(p for p in full[0].split("\n\n") if "llms-full.txt" not in p)

    written = {p.stem for p in (SITE / root / "docs").glob("*.md")}
    if written != {p for p, _, _ in pages}:
        problems.append(f"{root}llms.txt and {root}docs/*.md don't name the same pages: {written ^ {p for p, _, _ in pages}}")
    if [p for p, _, _ in pages] != [p for _, ps in contents("") for p, _, _ in ps]:
        problems.append(f"{root}llms.txt and llms.txt don't name the same pages in the same order")
    for n, (page, listed, about) in enumerate(pages):
        text = read(f"{root}docs/{page}.md")
        title, sections, main = body(f"{root}docs/{page}.md", text)
        if title != listed:
            problems.append(f"{root}docs/{page}.md is called {title!r}, and {listed!r} in llms.txt")
        if root and (SITE / "docs" / f"{page}.md").is_file():
            mine, english = outline(root, page), outline("", page)
            for what in mine:
                if mine[what] != english[what]:
                    problems.append(f"{root}docs/{page}.md: its {what} aren't the English page's: {mine[what]} and {english[what]}")
        mine = url(root, page)
        known[mine] = {i for i, _ in sections}

        toc = []
        for group, entries in groups:
            links = "\n".join(f'<li><a href="{url(root, p)}"{" aria-current=\"page\"" if p == page else ""}>{t}</a></li>' for p, t, _ in entries)
            toc.append(f"<p>{group}</p>\n<ul>\n{links}\n</ul>")
        here = "\n".join(f'<li><a href="#{i}">{inline(t)}</a></li>' for i, t in sections)
        step = lambda at, cls: f'<a class="{cls}" href="{url(root, pages[at][0])}"><small>{words[cls]}</small>{pages[at][1]}</a>' if 0 <= at < len(pages) else ""
        main = (
            # Beside the text on a wide screen; folded above it, behind a button, on a narrow one.
            f'<div class="toc"><input type="checkbox" id="toc"><label for="toc">{words["contents"]}</label>\n<nav aria-label="{words["contents"]}">\n' + "\n".join(toc) + "\n</nav></div>\n"
            f"<article>\n{main}\n"
            f'<div class="steps">{step(n - 1, "previous")}{step(n + 1, "next")}</div>\n</article>\n'
            f'<aside><nav aria-label="{words["here"]}"><p>{words["here"]}</p>\n<ul>\n{here}\n</ul>\n'
            f'<a class="source" href="/{root}docs/{page}.md">{words["source"]}</a></nav></aside>'
        )
        # A sentence of its own here, where llms.txt has it after the title.
        about = about.replace("`", "")
        about = about if about.startswith(name.lower()) else about[0].upper() + about[1:]
        markdown = f'\n<link rel="alternate" type="text/markdown" href="/{root}docs/{page}.md">'
        around = frame(tag, words, url("", page)[1:], f"{html.escape(title)} · {name}", about, markdown)
        made[mine.strip("/") + "/index.html"] = fill("docs", around | {"main": main})
        # One document out of many: each page's headings one level down, links with the address.
        fence, part = False, []
        for line in text.rstrip().splitlines():
            fence ^= line.startswith("```")
            if not fence and line.startswith("#"):
                line = "#" + re.sub(r" \{#[a-z0-9-]+\}$", "", line)
            if not fence and line.startswith("!["):
                continue
            part.append(line if fence else re.sub(r"\]\(/", f"]({BASE}/", line))
        full.append(re.sub(r"\n{3,}", "\n\n", "\n".join(part)))
    made[root + "llms-full.txt"] = "\n\n".join(full) + "\n"
    # The trial opens in the language of the page that leads to it (apps/desktop/assets/web/try.js).
    made = {p: x.replace('href="/try/"', f'href="/try/?lang={tag}"') if p.endswith(".html") else x for p, x in made.items()}
    made = {p: marked(x.replace("{{fonts}}", fonts(tag, x))) if p.endswith(".html") else x for p, x in made.items()}
    return made, known


def check_links(made, known):
    """Links within the site, in every page: to a page that is there, and a section it has."""
    texts = {**{str(p.relative_to(SITE)): p.read_text(encoding="utf-8") for p in SITE.rglob("*.html")}, **made}
    for path, text in texts.items():
        if not path.endswith(".html"):
            continue
        shared = dict(re.findall(r'<meta property="og:([a-z:]+)" content="([^"]*)">', text))
        if shared.get("url") != f"{BASE}/{path.removesuffix('index.html')}":
            problems.append(f"{path}: og:url isn't its address")
        if not (SITE / shared.get("image", "none").removeprefix(BASE + "/")).is_file():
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
    repo = re.search(r'const SOURCE: &str = "https://github\.com/([^"]+)"', BRAND)[1]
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
    # The style first: the pages' mark of it is of what it is in the end.
    style = marked(read("style.css"))
    if check and style != read("style.css"):
        problems.append("style.css names a font or a picture as it was: run scripts/site-docs.py")
    elif not check:
        (SITE / "style.css").write_text(style, encoding="utf-8", newline="\n")
    made, known = {}, {}
    for tag, _, _, root in LANGUAGES:
        if root and not (SITE / root / "llms.txt").is_file():
            problems.append(f"{root}: not written yet")
            continue
        m, k = build(tag, root)
        made |= m
        known |= k
    if missing := [p for p in problems if p.endswith("not written yet")]:
        sys.exit("\n".join(missing))
    check_links(made, known)
    # A page that is no longer in the contents, or a language that isn't there any more.
    for old in SITE.rglob("index.html"):
        if str(old.relative_to(SITE)) not in made:
            problems.append(f"{old.relative_to(SITE)} isn't made from anything: delete it")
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


if __name__ == "__main__":
    main()
