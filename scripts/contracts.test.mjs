// La orden que comprueba los contratos congelados, lanzada como proceso en un repositorio de
// ejemplo: lo que escribe, por dónde lo escribe, con qué estado termina y qué deja en el disco.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { CONTRACT_DIRECTORIES, MANIFEST } from "./architecture/contracts.mjs";
import { sha256 } from "./lib/hash.mjs";
import { run } from "./lib/process.mjs";

const SCRIPT = fileURLToPath(new URL("contracts.mjs", import.meta.url));
const CASE = "examples/interop/caso.slines";
const SCHEMA = "schemas/receipt.schema.json";
const LISTED = `${sha256("caso")}  ${CASE}\n${sha256("{}")}  ${SCHEMA}\n`;

/**
 * Lanza la orden en un repositorio de ejemplo, que se borra al terminar.
 * @param {Record<string, string>} files
 * @param {(launch: (...args: string[]) => { status: number | null, stdout: string, stderr: string }, root: string) => Promise<void>} check
 */
async function withRepository(files, check) {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-contracts-test-"));
  try {
    // Las dos carpetas de contratos existen siempre, tengan o no archivos.
    for (const directory of CONTRACT_DIRECTORIES)
      await mkdir(join(root, directory));
    for (const [file, text] of Object.entries(files)) {
      await mkdir(dirname(join(root, file)), { recursive: true });
      await writeFile(join(root, file), text);
    }
    await check(
      (...args) => run(process.execPath, [SCRIPT, ...args], { cwd: root }),
      root,
    );
  } finally {
    await rm(root, { recursive: true });
  }
}

/** @param {{ status: number | null, stdout: string, stderr: string }} result */
const said = ({ status, stdout, stderr }) => ({ status, stdout, stderr });

test("con los contratos intactos la orden lo dice por la salida y termina con 0", async () => {
  await withRepository(
    { [CASE]: "caso", [SCHEMA]: "{}", [MANIFEST]: LISTED },
    async (launch) => {
      assert.deepEqual(said(launch()), {
        status: 0,
        stdout: `Contratos congelados: 2 archivos coinciden con ${MANIFEST}\n`,
        stderr: "",
      });
    },
  );
});

test("lo que difiere, falta o sobra sale por el error, con la cuenta, y termina con 1", async () => {
  await withRepository(
    {
      [CASE]: "otro",
      "examples/interop/nuevo.slines": "nuevo",
      [MANIFEST]: LISTED,
    },
    async (launch, root) => {
      assert.deepEqual(said(launch()), {
        status: 1,
        stdout: "",
        stderr: [
          `difiere: ${CASE}`,
          `falta: ${SCHEMA}`,
          "sobra (no consta en el manifiesto): examples/interop/nuevo.slines",
          `Contratos congelados: 3 diferencias con ${MANIFEST}`,
          "",
        ].join("\n"),
      });
      // Sin `--add` la orden no escribe nada.
      assert.equal(await readFile(join(root, MANIFEST), "utf8"), LISTED);
    },
  );
});

test("--add escribe en el manifiesto solo los archivos nuevos, y lo dice", async () => {
  await withRepository(
    {
      [CASE]: "caso",
      [SCHEMA]: "{}",
      "examples/interop/nuevo.slines": "nuevo",
      [MANIFEST]: LISTED,
    },
    async (launch, root) => {
      assert.equal(launch().status, 1);
      const extended = `${LISTED}${sha256("nuevo")}  examples/interop/nuevo.slines\n`;
      assert.deepEqual(said(launch("--add")), {
        status: 0,
        stdout: [
          "Añadido al manifiesto: examples/interop/nuevo.slines",
          `Contratos congelados: 3 archivos coinciden con ${MANIFEST}`,
          "",
        ].join("\n"),
        stderr: "",
      });
      assert.equal(await readFile(join(root, MANIFEST), "utf8"), extended);
      // Ya consta: la comprobación sin `--add` pasa, y repetirlo no añade nada.
      assert.equal(launch().status, 0);
      assert.equal(
        launch("--add").stdout,
        `Contratos congelados: 3 archivos coinciden con ${MANIFEST}\n`,
      );
      assert.equal(await readFile(join(root, MANIFEST), "utf8"), extended);
    },
  );
});

test("una opción desconocida se rechaza con el uso, sin comprobar ni escribir nada", async () => {
  await withRepository(
    { [CASE]: "caso", "schemas/nuevo.json": "{}", [MANIFEST]: "" },
    async (launch, root) => {
      assert.deepEqual(said(launch("--add", "--force")), {
        status: 2,
        stdout: "",
        stderr: "Opción desconocida: --force. Uso: contracts.mjs [--add]\n",
      });
      assert.equal(await readFile(join(root, MANIFEST), "utf8"), "");
    },
  );
});
