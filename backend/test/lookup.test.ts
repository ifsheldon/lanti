// End-to-end through the real entry point: a subprocess fed one request on
// stdin, answered offline from recordings in test/fixtures/.
//
// The recordings were made with READER_BACKEND_RECORD=1 and then trimmed by
// hand to keep them small: the Crossref reply's <citation_list> was removed
// and the 404 page's body emptied (neither is read by the translators).

import { describe, expect, test } from "bun:test";
import { join } from "node:path";

const ROOT = join(import.meta.dir, "..");
const MAIN = join(ROOT, "src", "main.ts");
const FIXTURES = join(import.meta.dir, "fixtures");

async function run(stdin: string) {
  const proc = Bun.spawn([process.execPath, MAIN], {
    cwd: ROOT,
    stdin: new TextEncoder().encode(stdin),
    stdout: "pipe",
    stderr: "pipe",
    env: { ...process.env, READER_BACKEND_FIXTURES: FIXTURES, READER_BACKEND_RECORD: "", READER_BACKEND_DEBUG: "" },
  });
  const [out, code] = await Promise.all([new Response(proc.stdout).text(), proc.exited]);
  // Exactly one JSON line on stdout.
  expect(out.endsWith("\n")).toBe(true);
  expect(out.trimEnd().includes("\n")).toBe(false);
  return { reply: JSON.parse(out), code };
}

interface Entry {
  type: string;
  key: string;
  fields: Record<string, string>;
}

/** Minimal BibTeX reader: brace- or quote-delimited values, bare numbers and macros. */
function parseBibtex(src: string): Entry[] {
  const entries: Entry[] = [];
  let i = 0;
  const skipWs = () => {
    while (i < src.length && /\s/.test(src[i]!)) i++;
  };
  while ((i = src.indexOf("@", i)) !== -1) {
    const head = /^@(\w+)\s*\{\s*([^,\s]+)\s*,/.exec(src.slice(i));
    if (!head) throw new Error(`bad entry at ${i}`);
    i += head[0].length;
    const fields: Record<string, string> = {};
    for (;;) {
      skipWs();
      if (src[i] === "}") {
        i++;
        break;
      }
      const name = /^(\w[\w-]*)\s*=\s*/.exec(src.slice(i));
      if (!name) throw new Error(`bad field at ${i}: ${src.slice(i, i + 20)}`);
      i += name[0].length;
      let value = "";
      if (src[i] === "{") {
        let depth = 0;
        const start = i + 1;
        for (; i < src.length; i++) {
          if (src[i] === "\\") i++;
          else if (src[i] === "{") depth++;
          else if (src[i] === "}" && --depth === 0) break;
        }
        value = src.slice(start, i);
        i++;
      } else if (src[i] === '"') {
        const end = src.indexOf('"', i + 1);
        value = src.slice(i + 1, end);
        i = end + 1;
      } else {
        const bare = /^[\w.-]+/.exec(src.slice(i))!;
        value = bare[0];
        i += value.length;
      }
      fields[name[1]!.toLowerCase()] = value;
      skipWs();
      if (src[i] === ",") i++;
    }
    entries.push({ type: head[1]!.toLowerCase(), key: head[2]!, fields });
  }
  return entries;
}

/** Drops BibTeX case-protection braces: "Attention {Is} {All}" -> "Attention Is All". */
const plain = (s: string) => s.replace(/[{}]/g, "");

function expectEntry(reply: any, want: { type: string; title: string; firstAuthor: string; year: string }) {
  expect(reply.v).toBe(1);
  expect(reply.ok).toBe(true);
  expect(typeof reply.bibtex).toBe("string");
  expect(typeof reply.item).toBe("object");
  const entries = parseBibtex(reply.bibtex);
  expect(entries.length).toBe(1);
  const e = entries[0]!;
  expect(e.type).toBe(want.type);
  expect(plain(e.fields.title!)).toBe(want.title);
  expect(e.fields.author!.split(" and ")[0]).toBe(want.firstAuthor);
  expect(e.fields.year).toBe(want.year);
  expect(reply.item.title).toBe(want.title);
}

describe("lookup", () => {
  test("DOI", async () => {
    const { reply, code } = await run('{"v":1,"lookup":{"doi":"https://doi.org/10.1038/nature14539"}}');
    expect(code).toBe(0);
    expectEntry(reply, { type: "article", title: "Deep learning", firstAuthor: "LeCun, Yann", year: "2015" });
    expect(reply.item.DOI).toBe("10.1038/nature14539");
  });

  test("arXiv id", async () => {
    const { reply, code } = await run('{"v":1,"lookup":{"arxiv":"arXiv:1706.03762"}}');
    expect(code).toBe(0);
    expectEntry(reply, {
      type: "misc",
      title: "Attention Is All You Need",
      firstAuthor: "Vaswani, Ashish",
      // The year of the first version (the id's 1706), not of the latest (2023).
      year: "2017",
    });
    expect(parseBibtex(reply.bibtex)[0]!.fields.abstract).toStartWith("The dominant sequence transduction models");
  });

  test("ISBN", async () => {
    const { reply, code } = await run('{"v":1,"lookup":{"isbn":"978-0-262-03561-3"}}');
    expect(code).toBe(0);
    expectEntry(reply, { type: "book", title: "Deep learning", firstAuthor: "Goodfellow, Ian", year: "2016" });
  });

  test("unknown DOI", async () => {
    const { reply, code } = await run('{"v":1,"lookup":{"doi":"10.1038/nonexistent-doi-zz9"}}');
    expect(code).toBe(0);
    expect(reply).toMatchObject({ v: 1, ok: false, error: "not-found" });
    expect(typeof reply.message).toBe("string");
  });

  test("bad request", async () => {
    const { reply, code } = await run('{"v":1,"lookup":{"doi":"not a doi"}}');
    expect(code).toBe(2);
    expect(reply).toMatchObject({ v: 1, ok: false, error: "bad-request" });
  });
});
