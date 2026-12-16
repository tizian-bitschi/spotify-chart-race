import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [, , scenario, directory, status] = process.argv;
const expected = JSON.parse(readFileSync(new URL("./" + scenario + ".json", import.meta.url)));
assert.equal(status, String(expected.status), "Exitcode");
for (const [file, value] of Object.entries(expected.files)) {
  const raw = readFileSync(join(directory, file));
  const json = file.endsWith(".json");
  assert.deepStrictEqual(json ? JSON.parse(raw) : raw, json ? value : Buffer.from(value), file);
}
if (expected.error) {
  const stderr = readFileSync(join(directory, "stderr.txt"), "utf8");
  assert.ok(stderr.includes(expected.error), "Fehlende Diagnose " + expected.error);
}
