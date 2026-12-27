// `scripts/ios.sh` con simulador: el turno único de la máquina, el barrido de simuladores
// huérfanos, el simulador propio o el indicado y lo que queda al terminar, también si falla o lo
// detienen. Con Xcode, `simctl` y el cerrojo sustituidos (`ios-testing.mjs`): ningún simulador
// real se crea, se arranca ni se borra.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import {
  mkdtemp,
  readFile,
  stat,
  realpath,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { CORE, CREATED, MODEL, RUNTIME, iosWorld } from "./ios-testing.mjs";
import { POSIX } from "./testing.mjs";

/** @type {string} */
let directory;
/** @type {Awaited<ReturnType<typeof iosWorld>>} */
let ios;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(await mkdtemp(join(tmpdir(), "sealedlines-sim-")));
  ios = await iosWorld(directory);
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

const TURN = "lockf -s -t 0 9";
const FORMAT = "xcrun swift-format lint --strict --recursive mobile/ios";
/**
 * Lo que lanza el guion desde que tiene el xcframework hasta que acaban las pruebas.
 * @param {string} root
 * @param {string} simulator
 */
const APP = (root, simulator) => {
  const xcode = `-project mobile/ios/SealedLinesVerify.xcodeproj -scheme SealedLinesVerify -destination platform=iOS Simulator,id=${simulator} -derivedDataPath ${root}/target/ios/DerivedData`;
  return {
    build: `xcodebuild build-for-testing ${xcode} CODE_SIGNING_ALLOWED=NO`,
    install: `xcrun simctl install ${simulator} ${root}/target/ios/DerivedData/Build/Products/Debug-iphonesimulator/SealedLinesVerify.app`,
    test: `xcodebuild test-without-building ${xcode}`,
  };
};
/** @param {string[]} launched El nombre del simulador lleva el proceso del guion: se quita. */
const named = (launched) =>
  launched.map((line) =>
    line.replace(/SealedLinesVerify-\d+ /, "SealedLinesVerify-PID "),
  );

test(
  "crea su simulador, lo arranca, compila, instala, prueba y lo borra al terminar",
  { skip: !POSIX },
  async () => {
    const result = await ios("entero");
    assert.equal(result.status, 0, result.stderr);
    const app = APP(result.root, CREATED);
    assert.deepEqual(named(result.launched), [
      TURN,
      FORMAT,
      ...CORE(result.root),
      // El sistema más reciente primero, con el modelo de iPhone que ofrece.
      `xcrun simctl create SealedLinesVerify-PID ${MODEL} ${RUNTIME}`,
      `xcrun simctl boot ${CREATED}`,
      `xcrun simctl bootstatus ${CREATED}`,
      app.build,
      app.install,
      app.test,
      `xcrun simctl shutdown ${CREATED}`,
      `xcrun simctl delete ${CREATED}`,
    ]);
    const lines = result.stdout.split("\n");
    assert.equal(lines[0], "Formato y estilo de las fuentes Swift: sin avisos");
    assert.deepEqual(
      lines
        .slice(-4)
        .map((line) =>
          line.replace(/SealedLinesVerify-\d+$/, "SealedLinesVerify-PID"),
        ),
      [
        "Aplicación y pruebas en un simulador, sin firmar",
        `Simulador ${CREATED} arrancado: SealedLinesVerify-PID`,
        `SealedLines Verify para iOS: compilada y probada en el simulador ${CREATED}`,
        "",
      ],
    );
    // El cerrojo se crea vacío y nadie escribe en él.
    assert.equal(await readFile(result.lock, "utf8"), "");
    // Lo puede leer cualquier cuenta y solo lo escribe quien lo creó.
    assert.equal((await stat(result.lock)).mode & 0o777, 0o644);
  },
);

test(
  "el turno es de una ejecución: la segunda espera lo que se le diga o termina sin crear nada",
  { skip: !POSIX },
  async () => {
    const busy = await ios("turno", [], {
      env: { FAKE_TURN_TAKEN: "75", IOS_LOCK_WAIT: "0" },
    });
    assert.equal(busy.status, 1);
    assert.equal(
      busy.stderr,
      "Otra ejecución de scripts/ios.sh está usando el simulador. Espera a que termine.\n",
    );
    assert.deepEqual(busy.launched, [TURN]);

    const waited = await ios("turno", [], { env: { FAKE_TURN_TAKEN: "75" } });
    assert.equal(waited.status, 0, waited.stderr);
    assert.deepEqual(waited.launched.slice(0, 3), [
      TURN,
      "lockf -s -t 3600 9",
      FORMAT,
    ]);
    assert.equal(
      waited.stdout.split("\n")[0],
      "Otra ejecución de scripts/ios.sh está usando el simulador: se espera su final, hasta 3600 s",
    );

    const never = await ios("turno", [], {
      env: { FAKE_TURN_TAKEN: "75", FAKE_TURN_NEVER: "75", IOS_LOCK_WAIT: "7" },
    });
    assert.equal(never.status, 1);
    assert.equal(
      never.stderr,
      "La otra ejecución de scripts/ios.sh no ha terminado en 7 s. No se ha creado ningún simulador.\n",
    );
    assert.deepEqual(never.launched, [TURN, "lockf -s -t 7 9"]);

    for (const wrong of ["", "1h", "-1", "1.5"]) {
      const result = await ios("turno", [], { env: { IOS_LOCK_WAIT: wrong } });
      if (wrong === "") {
        // Vacía es como no darla.
        assert.equal(result.status, 0, result.stderr);
        continue;
      }
      assert.equal(result.status, 1, wrong);
      assert.equal(
        result.stderr,
        `IOS_LOCK_WAIT debe ser un número de segundos (es «${wrong}»).\n`,
      );
      assert.deepEqual(result.launched, []);
    }
    // Solo con el núcleo no hay simulador ni turno que pedir.
    const core = await ios("turno", ["--core"], {
      env: { FAKE_TURN_TAKEN: "75", IOS_LOCK_WAIT: "0" },
    });
    assert.equal(core.status, 0, core.stderr);
    assert.equal(core.launched.includes(TURN), false);
  },
);

test(
  "el cerrojo no se abre si es un enlace ni se escribe a través de él",
  { skip: !POSIX },
  async () => {
    const victim = join(directory, "archivo-ajeno");
    const lock = join(directory, "cerrojo-enlazado");
    await writeFile(victim, "contenido ajeno");
    await symlink(victim, lock);
    const message = `El cerrojo ${lock} no es un archivo corriente que se pueda leer (¿un enlace?). Bórralo y repite.\n`;
    const linked = await ios("enlace", [], {
      env: { SEALEDLINES_IOS_LOCK: lock },
    });
    assert.equal(linked.status, 1);
    assert.equal(linked.stderr, message);
    assert.deepEqual(linked.launched, []);
    assert.equal(await readFile(victim, "utf8"), "contenido ajeno");

    // Un enlace a un archivo que no existe no lo crea; una carpeta tampoco es un cerrojo.
    const dangling = join(directory, "cerrojo-colgado");
    await symlink(join(directory, "no-existe"), dangling);
    const second = await ios("enlace", [], {
      env: { SEALEDLINES_IOS_LOCK: dangling },
    });
    assert.equal(second.status, 1);
    assert.equal(existsSync(join(directory, "no-existe")), false);
    const folder = await ios("enlace", [], {
      env: { SEALEDLINES_IOS_LOCK: directory },
    });
    assert.equal(folder.status, 1);
    assert.deepEqual(folder.launched, []);

    // Un cerrojo que ya existe, con lo que tenga, se usa sin tocarlo.
    const old = join(directory, "cerrojo-viejo");
    await writeFile(old, "12345\n");
    const reused = await ios("enlace", [], {
      env: { SEALEDLINES_IOS_LOCK: old },
    });
    assert.equal(reused.status, 0, reused.stderr);
    assert.equal(await readFile(old, "utf8"), "12345\n");
  },
);

test(
  "al empezar borra los simuladores de ejecuciones que ya no existen, y ningún otro",
  { skip: !POSIX },
  async () => {
    const dead = "DEAD0000-0000-4000-8000-000000000002";
    const result = await ios("huerfanos", [], {
      env: { FAKE_ALIVE: "111 333" },
      devices: [
        "    SealedLinesVerify-111 (A11E0000-0000-4000-8000-000000000001) (Booted) ",
        `    SealedLinesVerify-222 (${dead}) (Shutdown) `,
        "    iPhone 99 (0THE0000-0000-4000-8000-000000000003) (Shutdown) ",
        "    SealedLinesVerify-x (BAD00000-0000-4000-8000-000000000004) (Shutdown) ",
        "    Copia de SealedLinesVerify-444 (C0C00000-0000-4000-8000-000000000005) (Shutdown) ",
      ],
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched.slice(0, 4), [
      TURN,
      `xcrun simctl shutdown ${dead}`,
      `xcrun simctl delete ${dead}`,
      FORMAT,
    ]);
    assert.equal(
      result.stdout.split("\n")[0],
      `Simulador huérfano borrado: SealedLinesVerify-222 (${dead})`,
    );
    // Los demás siguen: de todo lo lanzado, solo se apagan y borran el huérfano y el propio.
    const removed = result.launched.filter((line) =>
      /simctl (shutdown|delete) /.test(line),
    );
    assert.deepEqual(removed, [
      `xcrun simctl shutdown ${dead}`,
      `xcrun simctl delete ${dead}`,
      `xcrun simctl shutdown ${CREATED}`,
      `xcrun simctl delete ${CREATED}`,
    ]);
  },
);

test(
  "con un simulador indicado usa ese: lo arranca si estaba apagado, lo deja como estaba y no lo borra",
  { skip: !POSIX },
  async () => {
    const given = "61FE0000-0000-4000-8000-000000000006";
    const off = await ios("indicado", [], {
      env: { IOS_SIMULATOR_UDID: given },
      devices: [`    Mi iPhone (${given}) (Shutdown) `],
    });
    assert.equal(off.status, 0, off.stderr);
    const app = APP(off.root, given);
    assert.deepEqual(off.launched.slice(-6), [
      `xcrun simctl boot ${given}`,
      `xcrun simctl bootstatus ${given}`,
      app.build,
      app.install,
      app.test,
      `xcrun simctl shutdown ${given}`,
    ]);
    assert.match(
      off.stdout,
      new RegExp(`\nSimulador ${given} arrancado: Mi iPhone\n`),
    );

    const on = await ios("indicado", [], {
      env: { IOS_SIMULATOR_UDID: given },
      devices: [`    Mi iPhone (${given}) (Booted) `],
    });
    assert.equal(on.status, 0, on.stderr);
    assert.deepEqual(on.launched.slice(-4), [
      `xcrun simctl bootstatus ${given}`,
      app.build,
      app.install,
      app.test,
    ]);
    assert.equal(
      on.launched.some((line) => / (create|boot|shutdown|delete) /.test(line)),
      false,
    );

    const absent = await ios("indicado", [], {
      env: { IOS_SIMULATOR_UDID: given },
    });
    assert.equal(absent.status, 1);
    assert.equal(absent.stderr, `No existe el simulador ${given}.\n`);
  },
);
