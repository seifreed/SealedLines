import { open } from "node:fs/promises";
import { constants } from "node:fs";
import { verifyChain, MAX_FILE } from "./verify.mjs";
async function input(path) {
  const file = await open(
    path,
    constants.O_RDONLY |
      (constants.O_NOFOLLOW ?? 0) |
      (constants.O_NONBLOCK ?? 0),
  );
  try {
    const stat = await file.stat();
    if (!stat.isFile() || stat.size > MAX_FILE)
      throw new Error("Archivo inválido");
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
    if (used > MAX_FILE) throw new Error("Archivo demasiado grande");
    return buffer.subarray(0, used);
  } finally {
    await file.close();
  }
}
try {
  const args = process.argv.slice(2);
  let show = false,
    expected = null;
  const files = [];
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--show-text") show = true;
    else if (args[i] === "--receipt-id") {
      if (expected !== null || !args[i + 1]) throw new Error("Uso");
      expected = args[++i];
    } else if (args[i].startsWith("--")) throw new Error("Uso");
    else files.push(args[i]);
  }
  if (![1, 3].includes(files.length)) {
    console.error(
      "Uso: node verify/cli.mjs inicial.slines [peticion.slines ampliacion.slines] [--receipt-id IDENTIFICADOR] [--show-text]",
    );
    process.exitCode = 2;
  } else {
    const bytes = await Promise.all(files.map(input));
    const result = await verifyChain(
      bytes[0],
      bytes[1] ?? null,
      bytes[2] ?? null,
      expected,
    );
    console.log(
      JSON.stringify(
        {
          herramienta: "SealedLines Verify",
          ...result,
          lines: result.lines.map((l) =>
            l.kind === "revealed" && !show
              ? { kind: l.kind, position: l.position }
              : l,
          ),
          alcance:
            "Coherencia con el tramo firmado. No acredita autoría, identidad humana, origen ni chat completo. El par petición/respuesta se audita sin importarlo como estado local del visor.",
        },
        null,
        2,
      ),
    );
  }
} catch {
  console.error(
    "No se pudo verificar: archivo inválido o contexto incompatible. No se muestra contenido.",
  );
  process.exitCode = 1;
}
