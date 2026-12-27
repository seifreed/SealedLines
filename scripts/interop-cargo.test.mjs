import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { cargo } from "./interop/cargo.mjs";
import { run } from "./lib/process.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));

test("una orden de cargo que termina bien no detiene el ensayo", () => {
  assert.equal(cargo(["--version"], "cargo debe responder"), undefined);
});

test("una orden de cargo que falla detiene el ensayo, con su salida y su motivo", () => {
  // En un proceso aparte: la orden vuelca la salida de cargo en stderr antes de la aserción.
  const child = run(
    process.execPath,
    [
      "--input-type=module",
      "--eval",
      'import { cargo } from "./scripts/interop/cargo.mjs"; cargo(["orden-que-no-existe"], "El generador debe completar el ensayo");',
    ],
    { cwd: ROOT },
  );
  assert.notEqual(child.status, 0);
  assert.match(child.stderr, /orden-que-no-existe/);
  assert.match(
    child.stderr,
    /Falló cargo orden-que-no-existe \(estado 101\)\./,
  );
  assert.match(
    child.stderr,
    /AssertionError.*: El generador debe completar el ensayo/,
  );
});
