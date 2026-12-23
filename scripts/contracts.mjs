// Comprueba `examples/` y `schemas/` contra el manifiesto de huellas versionado. Sin argumentos
// termina con 1 si algo difiere, falta o sobra. Con `--add` añade al manifiesto los archivos
// nuevos (un caso de prueba adicional) y deja intactas las líneas existentes: cambiar o retirar
// un contrato exige editar su línea a mano, con su decisión y su versión de formato.
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  MANIFEST,
  compareContracts,
  extendManifest,
} from "./architecture/contracts.mjs";
import { readContracts } from "./architecture/disk.mjs";

const OPTIONS = ["--add"];

/**
 * @param {string[]} args Argumentos de la línea de órdenes.
 * @returns {Promise<number>} Código de salida.
 */
export async function main(args) {
  const unknown = args.filter((arg) => !OPTIONS.includes(arg));
  if (unknown.length > 0) {
    console.error(
      `Opción desconocida: ${unknown.join(" ")}. Uso: contracts.mjs [--add]`,
    );
    return 2;
  }
  const root = process.cwd();
  let contracts = await readContracts(root);
  if (args.includes("--add")) {
    const { text, added } = extendManifest(contracts);
    await writeFile(join(root, MANIFEST), text);
    for (const path of added) console.log(`Añadido al manifiesto: ${path}`);
    contracts = { ...contracts, manifest: text };
  }
  const findings = compareContracts(contracts);
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(
      `Contratos congelados: ${findings.length} diferencias con ${MANIFEST}`,
    );
    return 1;
  }
  console.log(
    `Contratos congelados: ${contracts.actual.size} archivos coinciden con ${MANIFEST}`,
  );
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
