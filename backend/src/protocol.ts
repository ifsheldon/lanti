// Request/reply shapes of the one-shot protocol (version 1) and identifier
// normalisation.
//
// Request (stdin, one JSON object):
//   {"v":1,"lookup":{"doi":"10.1038/nature14539"}}
//   {"v":1,"lookup":{"arxiv":"1706.03762"}}
//   {"v":1,"lookup":{"isbn":"9780262035613"}}
// Reply (stdout, one JSON object and a newline):
//   {"v":1,"ok":true,"bibtex":"@article{...}\n","item":{...}}
//   {"v":1,"ok":false,"error":"not-found"|"network"|"bad-request"|"internal","message":"..."}

export type Identifier =
  | { kind: "doi"; value: string }
  | { kind: "arxiv"; value: string }
  | { kind: "isbn"; value: string };

export type ErrorCode = "not-found" | "network" | "bad-request" | "internal";

export type Reply =
  | { v: 1; ok: true; bibtex: string; item: Record<string, unknown> }
  | { v: 1; ok: false; error: ErrorCode; message: string };

export class BadRequest extends Error {}

export function parseRequest(text: string): Identifier {
  let req: unknown;
  try {
    req = JSON.parse(text);
  } catch {
    throw new BadRequest("request is not valid JSON");
  }
  if (typeof req !== "object" || req === null || Array.isArray(req)) {
    throw new BadRequest("request must be a JSON object");
  }
  const r = req as Record<string, unknown>;
  if (r.v !== 1) throw new BadRequest('unsupported or missing protocol version (expected "v":1)');
  const lookup = r.lookup;
  if (typeof lookup !== "object" || lookup === null || Array.isArray(lookup)) {
    throw new BadRequest('missing "lookup" object');
  }
  const entries = Object.entries(lookup as Record<string, unknown>);
  if (entries.length !== 1) throw new BadRequest('"lookup" must have exactly one of doi, arxiv, isbn');
  const [kind, raw] = entries[0]!;
  if (typeof raw !== "string" || !raw.trim()) throw new BadRequest(`"${kind}" must be a non-empty string`);
  switch (kind) {
    case "doi":
      return { kind, value: normalizeDoi(raw) };
    case "arxiv":
      return { kind, value: normalizeArxiv(raw) };
    case "isbn":
      return { kind, value: normalizeIsbn(raw) };
    default:
      throw new BadRequest(`unknown identifier kind "${kind}" (expected doi, arxiv or isbn)`);
  }
}

export function normalizeDoi(raw: string): string {
  let s = raw.trim();
  try {
    s = decodeURIComponent(s);
  } catch {
    // Keep it as given; the pattern check below decides.
  }
  s = s.replace(/^doi:\s*/i, "").replace(/^https?:\/\/(dx\.)?doi\.org\//i, "");
  if (!/^10\.\d{4,9}\/\S+$/.test(s)) throw new BadRequest(`not a DOI: ${raw}`);
  return s;
}

// New-style ids (0704.0001 to 2412.12345, optional vN) and old-style
// archive/YYMMNNN ids (hep-th/9901001, math.GT/0309136, optional vN).
const ARXIV_NEW = /^\d{4}\.\d{4,5}(v\d+)?$/;
const ARXIV_OLD = /^[a-z-]+(\.[A-Z]{2})?\/\d{7}(v\d+)?$/;

export function normalizeArxiv(raw: string): string {
  const s = raw
    .trim()
    .replace(/^arxiv:\s*/i, "")
    .replace(/^https?:\/\/(www\.|export\.)?arxiv\.org\/(abs|pdf)\//i, "")
    .replace(/\.pdf$/i, "");
  if (!ARXIV_NEW.test(s) && !ARXIV_OLD.test(s)) throw new BadRequest(`not an arXiv id: ${raw}`);
  return s;
}

export function normalizeIsbn(raw: string): string {
  const s = raw
    .trim()
    .replace(/^isbn(-1[03])?:?\s*/i, "")
    .replace(/[\s-]/g, "")
    .toUpperCase();
  if (/^\d{9}[\dX]$/.test(s)) {
    let sum = 0;
    for (let i = 0; i < 10; i++) sum += (s[i] === "X" ? 10 : Number(s[i])) * (10 - i);
    if (sum % 11 === 0) return s;
  } else if (/^\d{13}$/.test(s)) {
    let sum = 0;
    for (let i = 0; i < 13; i++) sum += Number(s[i]) * (i % 2 ? 3 : 1);
    if (sum % 10 === 0) return s;
  }
  throw new BadRequest(`not a valid ISBN: ${raw}`);
}
