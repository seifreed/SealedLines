import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { exitCode } from "./architecture.mjs";
import { measure } from "./architecture/report.mjs";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, logged } from "./testing.mjs";

const CLEAN = [measure("C1", "Cumple", [])];
const BROKEN = [...CLEAN, measure("C2", "Incumple", ["a.rs:1: uno"])];

test("sin --enforce la medida informa y termina con 0, incumpla o no", () => {
  assert.equal(exitCode(CLEAN, []), 0);
  assert.equal(exitCode(BROKEN, []), 0);
});

test("con --enforce una medida que incumple termina con 1: es el control", () => {
  assert.equal(exitCode(BROKEN, ["--enforce"]), 1);
  assert.equal(exitCode(CLEAN, ["--enforce"]), 0);
});

// La orden entera, con cargo sustituido: lo que `exitCode` decide es lo que termina el proceso.
const SCRIPT = fileURLToPath(new URL("architecture.mjs", import.meta.url));
const CARGO = `printf '%s\\n' "$*" >>"$FAKE_LOG"
printf '{"workspace_root":"%s","packages":[]}' "$PWD"`;

test(
  "la orden pasa sus argumentos a esa decisión: informa sin --enforce y falla con él",
  { skip: !POSIX },
  async () => {
    const root = await mkdtemp(join(tmpdir(), "sealedlines-architecture-"));
    try {
      const path = await fakeCommands(join(root, "bin"), { cargo: CARGO });
      // Un contrato cuya huella no es la del manifiesto: al menos una medida incumple.
      await mkdir(join(root, "schemas"));
      await mkdir(join(root, "examples"));
      await mkdir(join(root, "scripts/architecture"), { recursive: true });
      await writeFile(join(root, "schemas/receipt.schema.json"), "{}");
      await writeFile(
        join(root, "scripts/architecture/contracts.sha256"),
        `${"0".repeat(64)}  schemas/receipt.schema.json\n`,
      );
      const log = join(root, "cargo.log");
      const env = { ...process.env, PATH: path, FAKE_LOG: log };
      /** @param {string[]} args */
      const measured = (args) =>
        run(process.execPath, [SCRIPT, ...args], { cwd: root, env });

      const report = measured([]);
      assert.equal(report.status, 0, report.stderr);
      assert.match(report.stdout, /^C\d+ .* INCUMPLE$/m);
      assert.match(report.stdout, /\nCrates medidos: 0\n/);
      assert.match(report.stdout, /\nMedidas que incumplen: [1-9]\d*\n$/);

      const control = measured(["--enforce"]);
      assert.equal(control.status, 1, control.stderr);
      assert.equal(control.stdout, report.stdout);

      const unknown = measured(["--enforce", "--strict"]);
      assert.equal(unknown.status, 2);
      assert.equal(unknown.stdout, "");
      assert.equal(
        unknown.stderr,
        "Opción desconocida: --strict. Uso: architecture.mjs [--enforce]\n",
      );
      // Los paquetes salen de cargo, sin red ni dependencias; la opción rechazada no llega a medir.
      assert.deepEqual(await logged(log), [
        "metadata --format-version 1 --no-deps --locked",
        "metadata --format-version 1 --no-deps --locked",
      ]);
    } finally {
      await rm(root, { recursive: true });
    }
  },
);
