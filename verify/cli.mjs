import { open } from "node:fs/promises";
import { constants } from "node:fs";

const USAGE =
  "Uso: node verify/cli.mjs inicial.slines [peticion.slines ampliacion.slines] [--receipt-id IDENTIFICADOR] [--show-text] [--help]";
// Única línea de error: texto constante, código estable e índice de archivo. Nunca incluye
// contenido de los archivos, argumentos, rutas ni mensajes de bibliotecas.
function fail(code, file = null) {
  const where = [1, 2, 3].includes(file) ? `, archivo ${file}` : "";
  console.error(
    `No se pudo verificar (${code}${where}). No se muestra contenido.`,
  );
  process.exitCode = 1;
}
// Devuelve null ante cualquier uso incorrecto: opción desconocida, --receipt-id repetido o sin
// valor, o un número de archivos distinto de uno o tres.
function parse(args) {
  const options = { show: false, expected: null, help: false, files: [] };
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--show-text") options.show = true;
    else if (args[i] === "--help") options.help = true;
    else if (args[i] === "--receipt-id") {
      if (options.expected !== null || !args[i + 1]) return null;
      options.expected = args[++i];
    } else if (args[i].startsWith("--")) return null;
    else options.files.push(args[i]);
  }
  if (!options.help && ![1, 3].includes(options.files.length)) return null;
  return options;
}
async function input(path, { VerifyError, MAX_FILE }) {
  let file;
  try {
    file = await open(
      path,
      constants.O_RDONLY |
        (constants.O_NOFOLLOW ?? 0) |
        (constants.O_NONBLOCK ?? 0),
    );
  } catch (error) {
    throw new VerifyError("E_READ", { cause: error });
  }
  try {
    const stat = await file.stat();
    if (!stat.isFile()) throw new VerifyError("E_READ");
    if (stat.size > MAX_FILE) throw new VerifyError("E_SIZE");
    const buffer = Buffer.alloc(MAX_FILE + 1);
    let used = 0;
    while (used < buffer.length) {
      const { bytesRead } = await file.read(
        buffer,
        used,
        buffer.length - used,
        used,
      );
      if (!bytesRead) break;
      used += bytesRead;
    }
    if (used > MAX_FILE) throw new VerifyError("E_SIZE");
    return buffer.subarray(0, used);
  } catch (error) {
    if (error instanceof VerifyError) throw error;
    throw new VerifyError("E_READ", { cause: error });
  } finally {
    await file.close();
  }
}
// JSON.stringify solo escapa C0. Se escapan además DEL, C1 (incluido el CSI de 8 bits), los
// separadores de línea Unicode, las marcas y controles bidireccionales y U+FEFF, que alterarían
// un terminal. Fuera de las cadenas el JSON es ASCII, así que el documento sigue siendo válido
// y se recupera el mismo texto al analizarlo.
const terminalSafe = (json) =>
  json.replace(
    /[\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069\ufeff]/g,
    (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`,
  );
async function main() {
  const options = parse(process.argv.slice(2));
  if (!options) {
    console.error(USAGE);
    process.exitCode = 2;
    return;
  }
  if (options.help) {
    console.log(USAGE);
    return;
  }
  // Importación diferida: sin dependencias instaladas se informa con un código, no con una traza.
  let lib;
  try {
    lib = await import("./verify.mjs");
  } catch (error) {
    return fail(
      error?.code === "ERR_MODULE_NOT_FOUND" ? "E_DEPENDENCIES" : "E_INTERNAL",
    );
  }
  try {
    const bytes = [];
    for (const [i, path] of options.files.entries()) {
      try {
        bytes.push(await input(path, lib));
      } catch (error) {
        error.file = i + 1;
        throw error;
      }
    }
    const result = await lib.verifyChain(
      bytes[0],
      bytes[1] ?? null,
      bytes[2] ?? null,
      options.expected,
    );
    console.log(
      terminalSafe(
        JSON.stringify(
          {
            herramienta: "SealedLines Verify",
            ...result,
            lines: result.lines.map((l) =>
              l.kind === "revealed" && !options.show
                ? { kind: l.kind, position: l.position }
                : l,
            ),
            alcance:
              "Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo. El par petición/respuesta se audita sin importarlo como estado local del visor.",
            ...(result.format === 2 && {
              relleno:
                "Formato 2: el número de posiciones es un cubo fijo y una posición privada puede ser relleno sin mensaje. No indica cuántos mensajes tiene el tramo.",
            }),
          },
          null,
          2,
        ),
      ),
    );
  } catch (error) {
    const known =
      error instanceof lib.VerifyError && lib.CODES.includes(error.code);
    fail(known ? error.code : "E_INTERNAL", known ? error.file : null);
  }
}
await main();
