// `scripts/ios.sh` cuando algo falla con el simulador ya pedido: qué dice, qué deja de lanzar y
// que el simulador propio se borra siempre. Con Xcode y `simctl` sustituidos (`ios-testing.mjs`).
import assert from "node:assert/strict";
import { mkdtemp, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { CREATED, MODEL, RUNTIME, iosWorld } from "./ios-testing.mjs";
import { POSIX } from "./testing.mjs";

/** @type {string} */
let directory;
/** @type {Awaited<ReturnType<typeof iosWorld>>} */
let ios;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(
    await mkdtemp(join(tmpdir(), "sealedlines-fail-")),
  );
  ios = await iosWorld(directory);
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

const RELEASED = [
  `xcrun simctl shutdown ${CREATED}`,
  `xcrun simctl delete ${CREATED}`,
];
/** @param {string[]} launched Lo lanzado, sin el proceso del guion en el nombre del simulador. */
const named = (launched) =>
  launched.map((line) =>
    line.replace(/SealedLinesVerify-\d+ /, "SealedLinesVerify-PID "),
  );
/**
 * La orden lanzada que casa con un patrón, para hacerla fallar en otra ejecución.
 * @param {string[]} launched
 * @param {RegExp} pattern
 */
const failing = (launched, pattern) =>
  launched.find((line) => pattern.test(line)) ?? "";

test(
  "sin formato Swift correcto no compila nada, y sin modelo o sin sistema no hay simulador",
  { skip: !POSIX },
  async () => {
    const format = "xcrun swift-format lint --strict --recursive mobile/ios";
    const style = await ios("formato", [], { env: { FAKE_FAILS: format } });
    assert.equal(style.status, 1);
    assert.equal(
      style.stderr,
      "Las fuentes Swift no pasan el control de formato y estilo. Para formatearlas: xcrun swift-format format --in-place --recursive mobile/ios\n",
    );
    assert.deepEqual(style.launched, ["lockf -s -t 0 9", format]);

    const models = await ios("sin-modelo", [], { env: { FAKE_MODELS: "" } });
    assert.equal(models.status, 1);
    assert.equal(
      models.stderr,
      "Este Xcode no ofrece ningún modelo de iPhone para el simulador.\n",
    );
    assert.equal(
      models.launched.some((line) => line.includes(" create ")),
      false,
    );

    // El sistema más reciente no deja crear: se usa el anterior.
    const older = "com.apple.CoreSimulator.SimRuntime.iOS-98-0";
    const fallback = await ios("sistema", [], {
      env: { FAKE_USABLE_RUNTIME: older },
    });
    assert.equal(fallback.status, 0, fallback.stderr);
    assert.deepEqual(
      named(fallback.launched).filter((line) => line.includes(" create ")),
      [
        `xcrun simctl create SealedLinesVerify-PID ${MODEL} ${RUNTIME}`,
        `xcrun simctl create SealedLinesVerify-PID ${MODEL} ${older}`,
      ],
    );
    const none = await ios("sistema", [], {
      env: { FAKE_USABLE_RUNTIME: "ninguno" },
    });
    assert.equal(none.status, 1);
    assert.equal(
      none.stderr,
      "No se pudo crear el simulador. Instala un sistema de iOS en Xcode > Settings > Components.\n",
    );
    // No quedó nada que apagar ni que borrar.
    assert.equal(
      none.launched.some((line) => / (shutdown|delete) /.test(line)),
      false,
    );
  },
);

test(
  "si el simulador no arranca o la aplicación no compila, se dice y el simulador se borra",
  { skip: !POSIX },
  async () => {
    const usual = await ios("pasos");
    assert.equal(usual.status, 0, usual.stderr);
    /** @type {[RegExp, string, string[]][]} */
    const steps = [
      [
        / simctl boot /,
        `No se pudo arrancar el simulador ${CREATED} (estado: Shutdown).`,
        // No llegó a arrancarlo: solo lo borra.
        RELEASED.slice(1),
      ],
      [
        / simctl bootstatus /,
        `El simulador ${CREATED} no terminó de arrancar.`,
        RELEASED,
      ],
      [
        /^xcodebuild build-for-testing /,
        "La aplicación o sus pruebas no compilan.",
        RELEASED,
      ],
    ];
    for (const [pattern, message, released] of steps) {
      const step = failing(usual.launched, pattern);
      assert.notEqual(step, "", String(pattern));
      const result = await ios("pasos", [], { env: { FAKE_FAILS: step } });
      assert.equal(result.status, 1, step);
      assert.equal(result.stderr, `${message}\n`);
      const at = result.launched.indexOf(step);
      assert.deepEqual(result.launched.slice(at + 1), released, step);
    }
  },
);

test(
  "espera a que el simulador instale la aplicación, hasta tres minutos, y si no, lo diagnostica",
  { skip: !POSIX },
  async () => {
    const slow = await ios("instala", [], { env: { FAKE_INSTALL_AFTER: "2" } });
    assert.equal(slow.status, 0, slow.stderr);
    assert.deepEqual(
      slow.launched.filter((line) => line.startsWith("sleep ")),
      ["sleep 5", "sleep 5"],
    );
    assert.match(
      slow.stdout,
      /\nEl simulador tardó 10 s en poder instalar la aplicación\nSealedLines Verify para iOS: /,
    );
    const quick = await ios("instala");
    assert.doesNotMatch(quick.stdout, /tardó/);

    const never = await ios("instala", [], {
      env: { FAKE_INSTALL_AFTER: "999" },
    });
    assert.equal(never.status, 1);
    assert.equal(
      never.launched.filter((line) => line === "sleep 5").length,
      36,
    );
    assert.equal(
      never.stderr,
      [
        `Diagnóstico del fallo en el simulador ${CREATED}`,
        "  estado: Booted",
        "  sistema: -- iOS 99.0 --",
        "  aplicaciones registradas: 2",
        "  org.sealedlines.verify: el sistema no la conoce",
        "  compilada: sí (0x2(adhoc), Sealed Resources=none)",
        `El simulador ${CREATED} no instala la aplicación tras 180 s.`,
        "",
      ].join("\n"),
    );
    // Si la compilación no dejó la aplicación, el diagnóstico lo dice.
    const absent = await ios("instala", [], {
      env: { FAKE_NO_APP: "1", FAKE_INSTALL_AFTER: "999" },
    });
    assert.equal(absent.status, 1);
    assert.equal(absent.stderr.split("\n").at(-3), "  compilada: no");
    assert.equal(
      never.launched.some((line) => line.includes("test-without-building")),
      false,
    );
    assert.deepEqual(never.launched.slice(-2), RELEASED);
  },
);

test(
  "unas pruebas que fallan se diagnostican y el simulador se borra; una señal lo borra igual",
  { skip: !POSIX },
  async () => {
    const usual = await ios("pruebas");
    const step = failing(usual.launched, /^xcodebuild test-without-building /);
    const failed = await ios("pruebas", [], {
      env: { FAKE_FAILS: step, FAKE_REGISTERED: "1" },
    });
    assert.equal(failed.status, 1);
    const lines = failed.stderr.split("\n");
    assert.equal(lines[0], `Diagnóstico del fallo en el simulador ${CREATED}`);
    assert.equal(lines[4], "  org.sealedlines.verify: instalada y registrada");
    assert.equal(
      lines.at(-2),
      `Las pruebas de la aplicación no han pasado en el simulador ${CREATED}.`,
    );
    assert.doesNotMatch(failed.stdout, /compilada y probada/);
    assert.deepEqual(failed.launched.slice(-2), RELEASED);

    const stopped = await ios("pruebas", [], { env: { FAKE_SIGNAL: "1" } });
    assert.equal(stopped.status, 1);
    assert.doesNotMatch(stopped.stdout, /compilada y probada/);
    assert.deepEqual(stopped.launched.slice(-2), RELEASED);
  },
);
