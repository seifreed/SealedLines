import assert from "node:assert/strict";
import { mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
// Windows no tiene tope de tamaño por archivo: allí el guion lo dice y sigue.
const ENFORCED = process.platform !== "win32";

/**
 * Ejecuta una orden de shell tras incluir el guion, como hacen los controles.
 * @param {string} command
 * @param {Record<string, string>} [extra]
 */
function limited(command, extra = {}) {
  const env = { ...process.env, ...extra };
  if (!("SEALEDLINES_FILE_LIMIT_KB" in extra)) {
    delete env.SEALEDLINES_FILE_LIMIT_KB;
  }
  return run("sh", ["-uc", `. scripts/file-limit.sh; ${command}`], {
    cwd: ROOT,
    env,
  });
}

test(
  "sin indicar nada el tope es de 4 GiB, en bloques de 512 bytes",
  {
    skip: !ENFORCED,
  },
  () => {
    const result = limited("ulimit -f");
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout.trim(), String(4 * 1024 * 1024));
  },
);

test(
  "lo que escribe más allá del tope se detiene y el archivo no lo pasa",
  {
    skip: !ENFORCED,
  },
  () => {
    const directory = mkdtempSync(join(tmpdir(), "sealedlines-limit-"));
    try {
      const file = join(directory, "sin-fin");
      const within = limited(
        `dd if=/dev/zero of='${file}' bs=1024 count=32 2>/dev/null`,
        { SEALEDLINES_FILE_LIMIT_KB: "64" },
      );
      assert.equal(
        within.status,
        0,
        "32 KiB caben en un tope de 64 KiB, cuente el shell como cuente",
      );
      assert.equal(statSync(file).size, 32 * 1024);
      const beyond = limited(
        `dd if=/dev/zero of='${file}' bs=1024 count=65 2>/dev/null`,
        { SEALEDLINES_FILE_LIMIT_KB: "64" },
      );
      assert.notEqual(beyond.status, 0, "un KiB más que el tope no cabe");
      assert.ok(statSync(file).size <= 64 * 1024, String(statSync(file).size));
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  },
);

test(
  "un tope menor que ya traiga el entorno se respeta, y uno mayor se baja",
  {
    skip: !ENFORCED,
  },
  () => {
    const lower = run(
      "sh",
      ["-uc", "ulimit -f 10; . scripts/file-limit.sh; ulimit -f"],
      { cwd: ROOT, env: { ...process.env, SEALEDLINES_FILE_LIMIT_KB: "64" } },
    );
    assert.equal(lower.stdout.trim(), "10");
    const higher = run(
      "sh",
      ["-uc", "ulimit -f 1000; . scripts/file-limit.sh; ulimit -f"],
      { cwd: ROOT, env: { ...process.env, SEALEDLINES_FILE_LIMIT_KB: "64" } },
    );
    assert.equal(higher.stdout.trim(), "64");
  },
);

test("unlimited quita el tope y un valor que no es un número se rechaza", () => {
  const before = run("sh", ["-uc", "ulimit -f"], { cwd: ROOT }).stdout;
  const free = limited("ulimit -f", { SEALEDLINES_FILE_LIMIT_KB: "unlimited" });
  assert.equal(free.status, 0, free.stderr);
  assert.equal(free.stdout, before);
  for (const wrong of ["", "4G", "-1", "1.5"]) {
    const result = limited("printf seguido", {
      SEALEDLINES_FILE_LIMIT_KB: wrong,
    });
    if (wrong === "") {
      // Vacía es como no darla: vale el tope por omisión.
      assert.equal(result.status, 0, result.stderr);
      continue;
    }
    assert.equal(result.status, 2, wrong);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, /SEALEDLINES_FILE_LIMIT_KB/);
  }
});
