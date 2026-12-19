// Identifier → Zotero item → BibTeX, through Zotero's own search and export
// translation.

import { loadZotero } from "./zotero.ts";
import type { Identifier } from "./protocol.ts";

// Zotero's "BibTeX" export translator (classic field names, not BibLaTeX).
const BIBTEX_TRANSLATOR_ID = "9cb70025-a888-4a29-a210-93ec52da40d4";

export class NotFoundError extends Error {
  override name = "NotFoundError";
}

export interface LookupResult {
  /** Zotero API JSON for the item (without the random key/version). */
  item: Record<string, unknown>;
  bibtex: string;
}

export async function lookup(id: Identifier): Promise<LookupResult> {
  const Z = loadZotero();

  const search = new Z.Translate.Search();
  // setIdentifier builds the search item every search translator's
  // detectSearch() inspects (DOI, ISBN, arXiv).
  search.setIdentifier(
    id.kind === "doi" ? { DOI: id.value } : id.kind === "isbn" ? { ISBN: id.value } : { arXiv: id.value },
  );
  const translators = await search.getTranslators();
  if (!translators.length) throw new Error(`no search translator accepts this ${id.kind}`);
  search.setTranslator(translators);

  let items: any[];
  try {
    items = await search.translate({ libraryID: false, saveAttachments: false });
  } catch (e) {
    if (e === search.ERROR_NO_RESULTS) throw new NotFoundError(String(e));
    throw e;
  }
  const first = items?.find((it: any) => it.itemType !== "note" && it.itemType !== "attachment");
  if (!first) throw new NotFoundError("no item returned");

  // Same conversion translation-server's search endpoint returns. Child
  // notes come back as extra entries; only the parent is kept.
  const [apiItem] = Z.Utilities.Item.itemToAPIJSON(first);
  delete apiItem.key;
  delete apiItem.version;
  // The access date is the moment of this lookup, not a fact about the work.
  // Left in, the same identifier would give different bytes on every run
  // (BibTeX `urldate`), and a later "has this record changed?" comparison
  // would always say yes.
  delete apiItem.accessDate;

  if (id.kind === "arxiv" && apiItem.itemType === "preprint") {
    const first = arxivFirstVersionDate(id.value);
    if (first) apiItem.date = first;
  }

  const bibtex = await exportBibtex(Z, structuredClone(apiItem));
  return { item: apiItem, bibtex };
}

/**
 * The year and month an arXiv id was first submitted, as "YYYY-MM": the id
 * starts with YYMM (new style, since 0704) or ends with YYMMNNN (old style,
 * 9107 to 0703). The arXiv translator dates a preprint by its latest
 * version, so 1706.03762 would be a 2023 paper; a preprint is cited by when
 * it appeared. An item that arXiv links to a published DOI is not a preprint
 * here and keeps the publication date.
 */
function arxivFirstVersionDate(id: string): string | null {
  const m = /^(\d{2})(\d{2})\.\d{4,5}/.exec(id) ?? /\/(\d{2})(\d{2})\d{3}/.exec(id);
  if (!m) return null;
  const yy = Number(m[1]);
  const month = Number(m[2]);
  if (month < 1 || month > 12) return null;
  // arXiv began in 1991: 91-99 are the 1990s, everything else this century.
  return `${yy >= 91 ? 1900 + yy : 2000 + yy}-${m[2]}`;
}

async function exportBibtex(Z: any, item: any): Promise<string> {
  // The export path keys items by URI; there is no library here.
  item.uri = "";
  // BibTeX.js declares minVersion 2.1.9, so the framework hands it items in
  // the pre-4.0.27 "legacy" export format, which has SQL-style dates; ISO
  // dates would come out as "2026-12-19TZ". translation-server's export
  // endpoint does the same conversion.
  for (const field of ["dateAdded", "dateModified"]) {
    if (item[field]) item[field] = Z.Date.isoToSQL(item[field]);
  }
  const translate = new Z.Translate.Export();
  translate.setTranslator(BIBTEX_TRANSLATOR_ID);
  // exportCharset UTF-8 keeps non-ASCII characters as they are instead of
  // mapping them to LaTeX accent macros (BibTeX.js only maps for other
  // charsets). No notes: they would add an `annote` field.
  translate.setDisplayOptions({
    exportCharset: "UTF-8",
    exportNotes: false,
    exportFileData: false,
    useJournalAbbreviation: false,
  });
  translate.setItems([item]);
  await new Promise<void>((resolve, reject) => {
    translate.setHandler("done", (_obj: unknown, ok: boolean) => (ok ? resolve() : reject(new Error("BibTeX export failed"))));
    translate.setHandler("error", (_obj: unknown, err: unknown) => reject(err instanceof Error ? err : new Error(String(err))));
    translate.translate();
  });
  let out: string = translate.string ?? "";
  out = out.replace(/^\s+/, "").replace(/\s+$/, "");
  if (!out.startsWith("@")) throw new Error("BibTeX export produced no entry");
  return out + "\n";
}
