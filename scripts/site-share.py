#!/usr/bin/env -S uv run --script
# /// script
# dependencies = ["playwright", "pillow"]
# ///
"""The picture that sites show with a link to ours: site/pics/share-<language>.png, 1200 x 630.

  scripts/site-share.py [<a Chromium already here>]

Run it when the home page's headline, its colours or its screenshots change, and commit the pictures.
The name and the headline are the home page's, the colours the site's (light), the windows
site/pics. Without a path it is drawn by playwright's own Chromium (`uvx playwright install
chromium`). The Chinese one needs a Chinese system font.
"""
import functools
import http.server
import io
import pathlib
import re
import sys
import threading

from PIL import Image
from playwright.sync_api import sync_playwright

SITE = pathlib.Path(__file__).resolve().parent.parent / "site"
# The page, and what its headline and name need to fill the left side alike.
LANGUAGES = {
    "en": ("index.html", "--size: 58px; --line-height: 66px; --name: 45px"),
    "zh": ("zh/index.html", "--size: 56px; --line-height: 80px; --name: 56px"),
}
STYLE = """
body { width: 1200px; height: 630px; overflow: hidden; position: relative; background: var(--band); color: var(--band-text); }
.name { position: absolute; left: 64px; top: 56px; display: flex; align-items: center; gap: 15px; }
.name svg { height: var(--name); width: auto; fill: currentColor; stroke: currentColor; stroke-linejoin: round; }
.name .mark { height: 42px; stroke: none; }
h1 { position: absolute; left: 62px; bottom: 56px; width: 500px; color: inherit; font-size: var(--size); line-height: var(--line-height); text-wrap: wrap; }
h1:lang(en) { width: 440px; }
h1 span { display: block; }
/* The library behind, and a paper with a marked sentence in front, both running off the edge. */
.window { position: absolute; border-radius: 14px; overflow: hidden; box-shadow: 0 0 0 1px rgb(27 42 92 / .10), 0 24px 60px -12px rgb(27 42 92 / .38); }
.window img { width: 100%; max-width: none; }
.library { left: 600px; top: 52px; width: 1000px; }
.paper { left: 704px; top: 222px; width: 560px; }
"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


def page(language):
    source, sizes = LANGUAGES[language]
    home = (SITE / source).read_text(encoding="utf-8")
    find = lambda pattern: re.search(pattern, home, re.S)[1]
    return (
        f'<!doctype html><html lang="{find(r"<html lang=.([^ >]+).>")}" data-theme="light" style="{sizes}"><meta charset="utf-8">'
        f'<link rel="stylesheet" href="/style.css"><style>{STYLE}</style><body>'
        f'<div class="name">{find(r"<a class=.name.[^>]*>(.*?)</a>")}</div><h1>{find(r"<h1>(.*?)</h1>")}</h1>'
        f'<div class="window library"><img src="/pics/{language}-lib-light.webp"></div>'
        f'<div class="window paper"><img src="/pics/{language}-read1-light.webp"></div>'
    )


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=SITE))
threading.Thread(target=server.serve_forever, daemon=True).start()
address = f"http://127.0.0.1:{server.server_port}/share"
with sync_playwright() as p:
    browser = p.chromium.launch(executable_path=sys.argv[1] if sys.argv[1:] else None)
    for language in LANGUAGES:
        tab = browser.new_page(viewport={"width": 1200, "height": 630}, device_scale_factor=2)
        tab.set_default_timeout(15000)
        html = page(language)
        tab.route(address, lambda route: route.fulfill(body=html, content_type="text/html; charset=utf-8"))
        tab.goto(address)
        tab.evaluate("document.fonts.ready.then(() => null)")
        # Drawn at twice the size and made smaller: the screenshots' small text stays clear.
        shot = Image.open(io.BytesIO(tab.screenshot())).convert("RGB").resize((1200, 630), Image.LANCZOS)
        out = SITE / "pics" / f"share-{language}.png"
        shot.save(out, optimize=True)
        print(f"{out.relative_to(SITE.parent)}: {out.stat().st_size:,} bytes")
    browser.close()
