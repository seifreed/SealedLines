import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { nativeComponents } from "./inventory/native.mjs";
import { collectNpm } from "./inventory/npm.mjs";
import { sha256 } from "./lib/hash.mjs";
import { present } from "./testing.mjs";

async function npmNoticeFixture(root) {
  await mkdir("node_modules/synthetic", { recursive: true });
  await writeFile(
    "node_modules/synthetic/package.json",
    JSON.stringify({ version: "1.0.0" }),
  );
  await writeFile(
    "node_modules/synthetic/LICENSE",
    "Licencia local sintética\n",
  );
  await mkdir("node_modules/phase-only", { recursive: true });
  await writeFile(
    "node_modules/phase-only/package.json",
    JSON.stringify({ version: "2.0.0" }),
  );
  await mkdir(join(root, "docs/third-party"), { recursive: true });
  const supplement = "Aviso suplementario sintético\n";
  await writeFile(join(root, "docs/third-party/synthetic.txt"), supplement);
  return { supplement, ref: "pkg:npm/synthetic@1.0.0" };
}

test("una dependencia obligatoria del lock sin package.json hace fallar el inventario", async () => {
  const root = await mkdtemp(join(tmpdir(), "inventory-npm-required-"));
  const previous = process.cwd();
  try {
    process.chdir(root);
    const path = "node_modules/a/node_modules/b/node_modules/required";
    await mkdir(path, { recursive: true });
    await assert.rejects(
      collectNpm({
        lock: {
          packages: {
            "": {},
            [path]: { name: "required", version: "1.0.0" },
          },
        },
        node: "pkg:generic/node@1.0.0",
        notices: { texts: new Map(), supplements: {} },
      }),
      /package\.json/,
    );
  } finally {
    process.chdir(previous);
    await rm(root, { recursive: true, force: true });
  }
});

test("npm conserva fases y cuenta avisos locales y suplementarios", async () => {
  const root = await mkdtemp(join(tmpdir(), "inventory-npm-notices-"));
  const previous = process.cwd();
  try {
    process.chdir(root);
    const { supplement, ref } = await npmNoticeFixture(root);
    const notices = {
      texts: new Map(),
      supplements: {
        [ref]: [
          {
            file: "synthetic.txt",
            sha256: sha256(supplement),
            url: "https://example.invalid/synthetic-notice",
          },
        ],
      },
    };
    const result = await collectNpm({
      lock: {
        packages: {
          "": {},
          "node_modules/synthetic": {
            name: "synthetic",
            version: "1.0.0",
            license: "MIT",
          },
          "node_modules/phase-only": {
            name: "phase-only",
            version: "2.0.0",
            dev: true,
          },
        },
      },
      node: "pkg:generic/node@1.0.0",
      notices,
    });
    assert.equal(result.missing[0].phase, "development");
    assert.equal(notices.texts.size, 2);
    assert.ok(
      [...notices.texts.values()].some((value) =>
        value.components.includes("synthetic@1.0.0: LICENSE"),
      ),
    );
    assert.ok(
      [...notices.texts.values()].some((value) =>
        value.components.includes(
          "synthetic@1.0.0: https://example.invalid/synthetic-notice",
        ),
      ),
    );
  } finally {
    process.chdir(previous);
    await rm(root, { recursive: true, force: true });
  }
});

test("un envoltorio nativo sin las versiones declaradas se rechaza", () => {
  const context = {
    packages: [{ name: "sqlcipher-src", version: "0.1.0+sqlcipher-4.1.0" }],
    phases: new Map([
      ["sqlcipher-src", present({ version: "0.1.0+sqlcipher-4.1.0" })],
    ]),
    refs: new Map(),
    checksums: new Map(),
  };
  assert.throws(() => nativeComponents(context), {
    message: "Revisa la versión nativa de sqlcipher-src",
  });
});
