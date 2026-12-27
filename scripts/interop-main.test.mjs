// La orden `interop.mjs` entera, con cargo sustituido: el sustituto deja en la carpeta lo que
// dejaría cada generador de Rust (emitido aquí con claves efímeras) y guarda lo que la segunda
// implementación escribe para que Rust lo lea.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { verifyChain } from "../verify/verify.mjs";
import { NODE_V1, NODE_V2 } from "./interop.mjs";
import { NAMES, RUST_V1, RUST_V2, emit, save } from "./interop-testing.mjs";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, logged } from "./testing.mjs";

/** @import { Files } from "./interop-testing.mjs" */

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const SCRIPT = fileURLToPath(new URL("interop.mjs", import.meta.url));
// `run … --example EJEMPLO -- CARPETA` y `test --locked -p PAQUETE PRUEBA -- …`.
const CARGO = `case "$1" in
  run) what=$7; printf '%s\\n' "cargo $*" >>"$FAKE_LOG" ;;
  test) what=$5; printf '%s\\n' "cargo $* con $SEALEDLINES_INTEROP_DIR" >>"$FAKE_LOG" ;;
  *) exit 64 ;;
esac
if [ "$what" = "\${FAKE_FAILS:-}" ]; then
  [ -z "\${FAKE_REMOVES:-}" ] || rm -rf "$TMPDIR"/sealedlines-interop-*
  printf '%s\\n' "salida de $what"
  printf '%s\\n' "fallo sintético de $what" >&2
  exit 3
fi
case "$1" in
  run) cp "$FAKE_FIXTURES/$what"/* "$9"/ ;;
  test)
    mkdir -p "$FAKE_KEEP/$what"
    cp "$SEALEDLINES_INTEROP_DIR"/*.slines "$FAKE_KEEP/$what"/
    printf 'test %s ... ok\\n\\ntest result: ok. 1 passed; 0 failed; 0 ignored\\n' "$what"
    ;;
esac`;
const DONE = [
  "Interoperabilidad de ida y vuelta Rust ↔ Identity Common TS: firmas, recibo estable y selección exacta comprobados.",
  "Interoperabilidad v2 de ida y vuelta Rust ↔ Identity Common TS: cubo de 16, señuelos de ambas bibliotecas y posiciones del recibo comprobados.",
  "Escritorio → Verify e Identity Common TS: la entrega y la ampliación que escribe la aplicación son del formato 2, con cubo de 16 y solo lo autorizado a la vista.",
];
const RUN = "cargo run --locked --quiet -p";
const TEST = "cargo test --locked -p sealedlines-protocol";
const STEPS = [
  `${RUN} sealedlines-protocol --example interop_generate -- <dir>`,
  `${TEST} interop_cross_platform -- --ignored --nocapture con <dir>`,
  `${RUN} sealedlines-protocol --example interop_generate_v2 -- <dir>/v2`,
  `${TEST} interop_v2_cross_platform -- --ignored --nocapture con <dir>/v2-node`,
  `${RUN} sealedlines-desktop --example interop_desktop -- <dir>/escritorio`,
];

/**
 * Un ensayo con lo que deja cada generador; `launch` lanza la orden y devuelve lo que pasó.
 * @param {Partial<Record<"interop_generate" | "interop_generate_v2" | "interop_desktop", Files>>} emitted
 *   Lo que deja cada generador, si no es una emisión correcta.
 * @param {(launch: (args?: string[], env?: Record<string, string>) => Promise<{ status: number | null, stdout: string, stderr: string, steps: string[], left: string[] }>, keep: string) => Promise<void>} check
 */
async function rehearsal(emitted, check) {
  const root = await mkdtemp(join(tmpdir(), "sealedlines-ensayo-"));
  try {
    const fixtures = join(root, "rust");
    const v2 = await emit(RUST_V2);
    for (const [example, names, files] of /** @type {const} */ ([
      ["interop_generate", NAMES.v1, await emit(RUST_V1)],
      ["interop_generate_v2", NAMES.v2, v2],
      ["interop_desktop", NAMES.v2, v2],
    ])) {
      await mkdir(join(fixtures, example), { recursive: true });
      await save(join(fixtures, example), names, emitted[example] ?? files);
    }
    const path = await fakeCommands(join(root, "bin"), { cargo: CARGO });
    const log = join(root, "cargo.log");
    const tmp = join(root, "tmp");
    const keep = join(root, "node");
    await mkdir(tmp);
    await check(async (args = [], env = {}) => {
      await rm(log, { force: true });
      const result = run(process.execPath, [SCRIPT, ...args], {
        cwd: ROOT,
        env: {
          ...process.env,
          PATH: path,
          TMPDIR: tmp,
          FAKE_LOG: log,
          FAKE_FIXTURES: fixtures,
          FAKE_KEEP: keep,
          FAKE_REMOVES: "",
          FAKE_FAILS: "",
          ...env,
        },
      });
      const steps = (await logged(log)).map((line) =>
        line.replaceAll(/\S*\/sealedlines-interop-[^/\s]+/g, "<dir>"),
      );
      return { ...result, steps, left: await readdir(tmp) };
    }, keep);
  } finally {
    await rm(root, { recursive: true });
  }
}

/**
 * @param {string} directory
 */
async function chainOf(directory) {
  /** @param {string} name */
  const bytes = (name) => readFile(join(directory, `${name}.slines`));
  const chain = await verifyChain(
    await bytes("initial"),
    await bytes("request"),
    await bytes("grant"),
  );
  return {
    format: chain.format,
    lines: chain.lines.map((line) =>
      line.kind === "revealed" ? line.text : null,
    ),
  };
}

test("las formas que emite la segunda implementación son tres mensajes y un tramo en un cubo de 16", () => {
  assert.deepEqual(
    [NODE_V1.version, NODE_V1.positions, NODE_V1.textOf(1)],
    [1, 3, "Mensaje ficticio de Node 1"],
  );
  assert.deepEqual([NODE_V2.version, NODE_V2.positions], [2, 16]);
  assert.deepEqual(
    [8, 9, 10, 11, 12].map((slot) => NODE_V2.textOf(slot)),
    [
      null,
      "Mensaje ficticio v2 de Node 9",
      "Mensaje ficticio v2 de Node 10",
      "Mensaje ficticio v2 de Node 11",
      null,
    ],
  );
});

test(
  "interop.mjs recorre los dos formatos y el escritorio, y deja a Rust lo que emite Node",
  { skip: !POSIX },
  () =>
    rehearsal({}, async (launch, keep) => {
      const result = await launch();
      assert.equal(result.stderr, "");
      assert.equal(result.status, 0);
      assert.equal(result.stdout, `${DONE.join("\n")}\n`);
      assert.deepEqual(result.steps, STEPS);
      // La carpeta del ensayo está en el temporal del sistema y no queda nada al terminar.
      assert.deepEqual(result.left, []);
      assert.deepEqual(await chainOf(join(keep, "interop_cross_platform")), {
        format: 1,
        lines: [
          null,
          "Mensaje ficticio de Node 2",
          "Mensaje ficticio de Node 3",
        ],
      });
      const v2 = await chainOf(join(keep, "interop_v2_cross_platform"));
      assert.equal(v2.format, 2);
      assert.deepEqual(
        v2.lines,
        Array.from({ length: 16 }, (_, index) =>
          index === 9 || index === 10
            ? `Mensaje ficticio v2 de Node ${index + 1}`
            : null,
        ),
      );
      const unknown = await launch(["--rapido"]);
      assert.equal(unknown.status, 2);
      assert.equal(unknown.stdout, "");
      assert.equal(
        unknown.stderr,
        "Opción desconocida: --rapido. Uso: interop.mjs\n",
      );
      assert.deepEqual(unknown.steps, []);
    }),
);

test(
  "interop.mjs se detiene en el paso de cargo que falla, dice cuál y limpia su carpeta",
  { skip: !POSIX },
  () =>
    rehearsal({}, async (launch) => {
      const failures = [
        [
          "interop_generate",
          "cargo run",
          "El generador Rust debe completar el ensayo",
        ],
        [
          "interop_cross_platform",
          "sh scripts/ignored-test.sh",
          "Rust debe aceptar la emisión nueva de la segunda implementación",
        ],
        [
          "interop_generate_v2",
          "cargo run",
          "El generador Rust v2 debe completar el ensayo",
        ],
        [
          "interop_v2_cross_platform",
          "sh scripts/ignored-test.sh",
          "Rust debe aceptar la emisión v2 de la segunda implementación",
        ],
        [
          "interop_desktop",
          "cargo run",
          "El escritorio debe completar el intercambio del ensayo",
        ],
      ];
      for (const [index, [what, command, expectation]] of failures.entries()) {
        const result = await launch([], { FAKE_FAILS: String(what) });
        assert.equal(result.status, 1, what);
        assert.deepEqual(result.steps, STEPS.slice(0, index + 1));
        assert.equal(
          result.stdout,
          DONE.slice(0, Math.floor(index / 2))
            .map((line) => `${line}\n`)
            .join(""),
        );
        assert.ok(
          result.stderr.includes(
            `salida de ${what}\nfallo sintético de ${what}\nFalló ${command} (estado 3).\n`,
          ),
          result.stderr,
        );
        assert.ok(
          result.stderr.includes(
            `AssertionError [ERR_ASSERTION]: ${expectation}\n`,
          ),
          result.stderr,
        );
        assert.deepEqual(result.left, []);
      }
    }),
);

test(
  "interop.mjs no tapa el fallo del generador aunque su carpeta ya no exista al limpiar",
  { skip: !POSIX },
  () =>
    rehearsal({}, async (launch) => {
      const result = await launch([], {
        FAKE_FAILS: "interop_generate",
        FAKE_REMOVES: "1",
      });
      assert.equal(result.status, 1);
      assert.match(result.stderr, /El generador Rust debe completar el ensayo/);
      assert.doesNotMatch(result.stderr, /ENOENT/);
      assert.deepEqual(result.left, []);
    }),
);

// Emisiones que el verificador propio acepta y la biblioteca no: las dos lecturas cuentan.
const swapped = () => emit({ ...RUST_V1, initialSlot: 2, grantSlot: 3 });
const wide = () => emit({ ...RUST_V2, positions: 32 });

test(
  "interop.mjs comprueba lo que deja cada generador antes de seguir",
  { skip: !POSIX },
  async () => {
    await rehearsal({ interop_generate: await swapped() }, async (launch) => {
      const result = await launch();
      assert.equal(result.status, 1);
      assert.deepEqual(result.steps, STEPS.slice(0, 1));
      assert.equal(result.stdout, "");
      assert.match(result.stderr, /AssertionError \[ERR_ASSERTION\]/);
      assert.deepEqual(result.left, []);
    });
    await rehearsal({ interop_generate_v2: await wide() }, async (launch) => {
      const result = await launch();
      assert.equal(result.status, 1);
      assert.deepEqual(result.steps, STEPS.slice(0, 3));
      assert.equal(result.stdout, `${DONE[0]}\n`);
      assert.match(result.stderr, /\n32 !== 16\n/);
    });
    await rehearsal({ interop_desktop: await wide() }, async (launch) => {
      const result = await launch();
      assert.equal(result.status, 1);
      assert.deepEqual(result.steps, STEPS);
      assert.equal(result.stdout, `${DONE[0]}\n${DONE[1]}\n`);
      assert.match(result.stderr, /\n32 !== 16\n/);
    });
  },
);
