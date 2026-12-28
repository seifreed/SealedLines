import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { walkFiles } from "./lib/walk.mjs";

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));
const SOURCES = join(
  ROOT,
  "mobile/android/app/src/main/java/org/sealedlines/verify",
);
const ADAPTER = "NativeDiagnostics.java";
const DIRECT_LOGGING =
  /(?:android\.util\.Log|\bLog\s*\.|System\s*\.\s*(?:out|err)|printStackTrace\s*\()/;

test("Android solo registra eventos cerrados desde NativeDiagnostics", async () => {
  const files = [];
  for await (const file of walkFiles(SOURCES))
    if (file.endsWith(".java")) files.push(file);

  const uses = [];
  for (const file of files) {
    const source = await readFile(file, "utf8");
    if (DIRECT_LOGGING.test(source)) uses.push(relative(SOURCES, file));
  }

  assert.deepEqual(uses, [ADAPTER]);
  const adapter = await readFile(join(SOURCES, ADAPTER), "utf8");
  assert.match(adapter, /enum Event\s*\{/);
  assert.match(adapter, /static void record\(Event event\)/);
  assert.match(adapter, /Log\.w\(TAG, event\.name\(\)\)/);
  assert.match(adapter, /Log\.e\(TAG, event\.name\(\)\)/);
  assert.doesNotMatch(adapter, /Throwable|Exception|String\s+message/);
});
