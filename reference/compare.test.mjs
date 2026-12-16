import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const script = fileURLToPath(new URL("./compare.mjs", import.meta.url));

function temporaryDirectory(t) {
  const dir = mkdtempSync(join(tmpdir(), "charts-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("Ein Millisekundenunterschied im ersten Tagesstand führt zu einem Fehler", t => {
  const dir = temporaryDirectory(t);
  const { files } = JSON.parse(readFileSync(new URL("./songs7.json", import.meta.url)));
  function compare() {
    for (const [name, value] of Object.entries(files)) {
      writeFileSync(join(dir, name), typeof value === "string" ? value : JSON.stringify(value));
    }
    const result = spawnSync(process.execPath, [script, "songs7", dir, "0"], { encoding: "utf8" });
    return result;
  }
  assert.equal(compare().status, 0);
  files["charts.json"].weeks[0].rows[0].ms++;
  const changed = compare();
  assert.equal(changed.status, 1);
  assert.match(changed.stderr, /charts.json/);
});

test("Eine fremde Fehlermeldung reicht bei leerer Wertung nicht aus", t => {
  const dir = temporaryDirectory(t);
  function compare(stderr) {
    writeFileSync(join(dir, "stderr.txt"), stderr);
    return spawnSync(process.execPath, [script, "empty", dir, "1"]).status;
  }
  assert.equal(compare("No qualifying tracks."), 0);
  assert.equal(compare("Disk full"), 1);
});
