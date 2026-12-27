import assert from "node:assert/strict";
import {
  chmod,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";

const SCRIPT = fileURLToPath(new URL("target-clean.sh", import.meta.url));
/** @type {string} */
let directory;
/** @type {string} */
let bin;
/** @type {string} */
let target;
/** @type {string} */
let log;

before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-target-clean-"));
  bin = join(directory, "bin");
  target = join(directory, "target");
  log = join(directory, "cargo-args");
  await mkdir(bin);
  const cargo = join(bin, "cargo");
  await writeFile(cargo, '#!/bin/sh\nprintf "%s\\n" "$@" >> "$CARGO_LOG"\n');
  await chmod(cargo, 0o755);
});

after(() => rm(directory, { recursive: true }));

/** @param {string[]} [args] */
const clean = (args = []) =>
  run("sh", [SCRIPT, ...args], {
    env: {
      ...process.env,
      PATH: `${bin}:${process.env.PATH}`,
      CARGO_LOG: log,
      CARGO_TARGET_DIR: target,
    },
  });

test("dry-run conserva la cobertura y la limpieza normal la elimina", async () => {
  const coverage = join(target, "llvm-cov-target");
  await mkdir(coverage, { recursive: true });
  await writeFile(join(coverage, "marker"), "synthetic");

  const preview = clean(["--dry-run"]);
  assert.equal(preview.status, 0, preview.stderr);
  assert.ok(
    preview.stdout
      .replaceAll("\\", "/")
      .startsWith(`Se borraría ${coverage.replaceAll("\\", "/")} (`),
  );
  await readFile(join(coverage, "marker"));
  assert.equal(await readFile(log, "utf8"), "clean\n--workspace\n--dry-run\n");

  const result = clean();
  assert.equal(result.status, 0, result.stderr);
  await assert.rejects(readFile(join(coverage, "marker")), { code: "ENOENT" });
  assert.equal(
    await readFile(log, "utf8"),
    "clean\n--workspace\n--dry-run\nclean\n--workspace\n",
  );
});
