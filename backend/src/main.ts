// One-shot entry point: one JSON request on stdin, one JSON reply line on
// stdout, then exit. See protocol.ts for the shapes.
//
// Exit codes: 0 whenever a reply was written (failures included), 2 for a
// malformed request (a bad-request reply is still written), 1 only if the
// process crashes before it can reply.

import { BadRequest, parseRequest, type Reply } from "./protocol.ts";
import { MissingRecordingError, NetworkError, setDeadline, wire } from "./http.ts";

const DEADLINE_MS = 20_000;

// stdout is reserved for the reply. Anything that logs through console.log
// (vendored code included) goes to stderr instead.
console.log = console.error;
console.info = console.error;
console.debug = console.error;
console.warn = console.error;

async function reply(r: Reply, code: number): Promise<never> {
  await Bun.write(Bun.stdout, JSON.stringify(r) + "\n");
  process.exit(code);
}

function fail(error: "not-found" | "network" | "bad-request" | "internal", message: string): Reply {
  return { v: 1, ok: false, error, message };
}

/** Maps a failed lookup to a reply, using what happened on the wire. */
function classify(e: unknown): Reply {
  if (e instanceof MissingRecordingError || wire.missingRecordings > 0) {
    return fail("internal", e instanceof MissingRecordingError ? e.message : wire.firstMissing);
  }
  if (e instanceof NetworkError) return fail("network", e.message);
  if ((e as Error)?.name === "NotFoundError") {
    if (wire.networkFailures > 0 || wire.serverErrors > 0) {
      return fail("network", "the metadata sources could not be reached or returned server errors");
    }
    return fail("not-found", "no metadata source knows this identifier");
  }
  const message = e instanceof Error ? e.message : String(e);
  return fail("internal", message.split("\n")[0] || "unknown error");
}

async function main() {
  const input = await Bun.stdin.text();
  let id;
  try {
    id = parseRequest(input);
  } catch (e) {
    if (e instanceof BadRequest) await reply(fail("bad-request", e.message), 2);
    throw e;
  }

  const deadline = new AbortController();
  setDeadline(deadline.signal);
  const timer = setTimeout(() => {
    deadline.abort();
    void reply(fail("network", `lookup did not finish within ${DEADLINE_MS / 1000} seconds`), 0);
  }, DEADLINE_MS);

  try {
    // Imported lazily so a bad request never pays for loading the framework.
    const { lookup } = await import("./lookup.ts");
    const result = await lookup(id);
    clearTimeout(timer);
    await reply({ v: 1, ok: true, bibtex: result.bibtex, item: result.item }, 0);
  } catch (e) {
    clearTimeout(timer);
    if (process.env.READER_BACKEND_DEBUG) console.error(e);
    await reply(classify(e), 0);
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
