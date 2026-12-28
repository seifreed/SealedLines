import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseJson, requireRecord } from "../lib/json.mjs";

/**
 * Evidencia que deja `scripts/package.mjs` en cada clon; se lee sin dar nada por supuesto.
 * @typedef {object} BuildReport
 * @property {string} [revision]
 * @property {string} [revisionAtEnd]
 * @property {boolean} [dirty]
 * @property {boolean} [sourceChangedDuringBuild]
 * @property {string} [platform]
 * @property {{ sha256?: string }} [executable]
 * @property {{ path?: string, sha256?: string }[]} [web]
 */

const SHA256 = /^[a-f0-9]{64}$/;

/**
 * @param {string} path
 * @returns {Promise<BuildReport>}
 */
export async function readReport(path) {
  const name = "artifacts/build.json";
  const text = await readFile(join(path, name), "utf8").catch((error) => {
    const { code } = /** @type {NodeJS.ErrnoException} */ (error);
    throw new Error(`${name}: ${code ?? "ilegible"}`);
  });
  return requireRecord(parseJson(text, name), name);
}

// El mensaje nombra el campo que no cuadra, sin volcar valores del informe.
/**
 * @param {BuildReport} report
 * @param {{ revision: string, platform: string }} expected
 */
export function checkReport(report, expected) {
  assert.equal(
    report.revision,
    expected.revision,
    "revision distinta de la prevista",
  );
  assert.equal(
    report.revisionAtEnd,
    expected.revision,
    "revisionAtEnd distinta de la prevista",
  );
  assert.equal(report.dirty, false, "dirty: árbol con cambios");
  assert.equal(
    report.sourceChangedDuringBuild,
    false,
    "sourceChangedDuringBuild: el código cambió al compilar",
  );
  assert.equal(report.platform, expected.platform, "platform distinta");
  assert.match(
    report.executable?.sha256 ?? "",
    SHA256,
    "executable.sha256 ausente o mal formado",
  );
  assert.ok(
    Array.isArray(report.web) && report.web.length > 0,
    "web: manifiesto vacío",
  );
  for (const file of report.web) {
    assert.ok(file?.path, "web: entrada sin path");
    assert.match(
      file.sha256 ?? "",
      SHA256,
      "web: sha256 ausente o mal formado",
    );
  }
}
