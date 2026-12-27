import assert from "node:assert/strict";
import { cp, mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { main } from "./accessibility.mjs";

test("la orden crea el directorio del informe y devuelve cero si todo se mide", async () => {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-accessibility-"));
  const source = fileURLToPath(new URL("..", import.meta.url));
  const cwd = process.cwd();
  const log = console.log;
  try {
    await mkdir(join(root, "ui", "src"), { recursive: true });
    await mkdir(join(root, "verify"), { recursive: true });
    await cp(
      join(source, "ui", "src", "styles"),
      join(root, "ui", "src", "styles"),
      {
        recursive: true,
      },
    );
    await cp(join(source, "verify", "web"), join(root, "verify", "web"), {
      recursive: true,
    });
    process.chdir(root);
    console.log = () => {};

    assert.equal(await main([]), 0);
    const report = JSON.parse(
      await readFile(join(root, "artifacts", "accessibility.json"), "utf8"),
    );
    assert.ok(report.results.length > 0);
  } finally {
    process.chdir(cwd);
    console.log = log;
    await rm(root, { recursive: true, force: true });
  }
});
