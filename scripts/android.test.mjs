// `scripts/android.sh` sin dispositivo: lo que exige del SDK antes de compilar, cómo compila el
// núcleo y las APK, y qué comprueba de la APK (solo pide la cámara y lleva las tres
// arquitecturas). Con el SDK, Gradle y Rust sustituidos (`android-testing.mjs`); las pruebas en
// dispositivo, en `android-device.test.mjs`.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, realpath, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import {
  BUILD,
  CAMERA,
  CHECKED,
  LIBRARIES,
  TARGETS,
  androidWorld,
} from "./android-testing.mjs";
import { POSIX } from "./testing.mjs";

/** @type {string} */
let directory;
/** @type {Awaited<ReturnType<typeof androidWorld>>} */
let android;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(await mkdtemp(join(tmpdir(), "sealedlines-apk-")));
  android = await androidWorld(directory);
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

test(
  "compila el núcleo para las tres ABI con el enlazador del NDK fijado, y las APK con Gradle",
  { skip: !POSIX },
  async () => {
    const result = await android("entero", [], {
      env: { SEALEDLINES_FILE_LIMIT_KB: "2048" },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [...BUILD(result.root), ...CHECKED]);
    const bin = `${result.sdk}/ndk/1.2.3/toolchains/llvm/prebuilt/darwin-x86_64/bin`;
    const clang = [
      `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=${bin}/aarch64-linux-android29-clang`,
      `CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=${bin}/armv7a-linux-androideabi29-clang`,
      `CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=${bin}/x86_64-linux-android29-clang`,
    ];
    // Cada destino con su enlazador y solo el suyo; ninguna orden del bucle hereda su entrada.
    const seen = result.seen.filter((line) => !line.startsWith("jobs="));
    assert.deepEqual(seen, [
      ...clang.flatMap((linker) => ["entrada=", linker]),
      `sdk=${result.sdk} en=${result.root}/mobile/android`,
    ]);
    const builds = result.seen.filter((line) => line.startsWith("jobs="));
    assert.equal(builds.length, 3);
    for (const line of builds) {
      const [, jobs, limit, input] =
        /^jobs=(\d*) tope=(\w+) entrada=(.*)$/.exec(line) ?? [];
      assert.equal(jobs, "3", line);
      assert.ok(Number(limit) > 0 && Number(limit) <= 2048, line);
      assert.equal(input, "", line);
    }
    const lines = result.stdout.split("\n");
    assert.match(lines[0] ?? "", /^Disco: el proyecto ocupa /);
    assert.deepEqual(lines.slice(1), [
      "Núcleo Rust para Android",
      "Pruebas Java, APK de depuración y APK de pruebas en dispositivo",
      "Permisos de la APK: solo android.permission.CAMERA",
      "Núcleo en la APK: arm64-v8a armeabi-v7a x86_64 ",
      "0000  target/android/app/outputs/apk/debug/app-debug.apk",
      "",
    ]);
    // Las bibliotecas quedan donde Gradle las recoge, una por ABI.
    for (const library of LIBRARIES)
      assert.ok(
        existsSync(
          join(result.root, "target/android/jniLibs", library.slice(4)),
        ),
        library,
      );
  },
);

test(
  "con --lint pasa además Android Lint; en Linux usa su NDK, y otro sistema o una opción desconocida se rechazan",
  { skip: !POSIX },
  async () => {
    const lint = await android("lint", ["--lint"], {
      env: { FAKE_SYSTEM: "Linux" },
    });
    assert.equal(lint.status, 0, lint.stderr);
    assert.deepEqual(lint.launched, [
      ...BUILD(lint.root, " lintDebug"),
      ...CHECKED,
    ]);
    assert.ok(
      lint.seen.includes(
        `CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=${lint.sdk}/ndk/1.2.3/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang`,
      ),
    );
    const other = await android("lint", [], {
      env: { FAKE_SYSTEM: "FreeBSD" },
    });
    assert.equal(other.status, 1);
    assert.equal(other.stderr, "Sistema no admitido para compilar la APK.\n");
    assert.deepEqual(other.launched, ["node scripts/cargo-jobs.mjs"]);
    const usage = await android("lint", ["--lint", "--todo"]);
    assert.equal(usage.status, 2);
    assert.equal(
      usage.stderr,
      "Uso: sh scripts/android.sh [--lint] [--device]\n",
    );
    assert.deepEqual(usage.launched, []);
  },
);

test(
  "lo que dejó una compilación anterior no pasa por lo de esta",
  { skip: !POSIX },
  async () => {
    // Sin presupuesto de disco no empieza.
    const full = await android("previo", [], {
      env: { SEALEDLINES_DISK_PROJECT_KB: "0" },
    });
    assert.equal(full.status, 1);
    assert.match(full.stderr, /^Disco: la carpeta del proyecto ocupa /);
    assert.deepEqual(full.launched, []);
    // Una biblioteca de otra ABI y unos resultados de pruebas anteriores se borran antes.
    const first = await android("previo");
    const stale = join(first.root, "target/android/jniLibs/mips/vieja.so");
    const results = join(
      first.root,
      "target/android/app/outputs/androidTest-results/connected/viejo.xml",
    );
    for (const file of [stale, results]) {
      await mkdir(join(file, ".."), { recursive: true });
      await writeFile(file, "anterior");
    }
    const again = run(first);
    assert.equal(again.status, 0, again.stderr);
    assert.equal(existsSync(stale), false);
    assert.equal(existsSync(results), false);
  },
);

/** Vuelve a lanzar el guion sobre el mismo repositorio sintético, sin rehacerlo. */
function run(/** @type {Awaited<ReturnType<typeof android>>} */ first) {
  return spawnSync("sh", [`${first.root}/scripts/android.sh`], {
    cwd: directory,
    encoding: "utf8",
    env: {
      PATH: join(directory, "bin"),
      HOME: join(first.root, "cuenta"),
      ANDROID_HOME: first.sdk,
      FAKE_LOG: join(first.root, "lanzado.log"),
      FAKE_SEEN: join(first.root, "visto.log"),
    },
  });
}

test(
  "sin el SDK, el NDK o las build-tools fijados no compila nada",
  { skip: !POSIX },
  async () => {
    /**
     * @param {string} message
     * @param {Parameters<typeof android>[2]} options
     */
    const refused = async (message, options) => {
      const result = await android("sdk", [], options);
      assert.equal(result.status, 1, message);
      assert.equal(result.stderr, `${message}\n`);
      assert.deepEqual(result.launched, ["node scripts/cargo-jobs.mjs"]);
    };
    await refused("No se encuentra el SDK de Android. Define ANDROID_HOME.", {
      env: { ANDROID_HOME: "" },
    });
    await refused("No se encuentra el SDK de Android. Define ANDROID_HOME.", {
      env: { ANDROID_HOME: join(directory, "no-existe") },
    });
    await refused('Falta el NDK 1.2.3. Instálalo con: sdkmanager "ndk;1.2.3"', {
      missing: ["sdk/ndk"],
    });
    await refused(
      'Faltan las build-tools 9.9.9. Instálalas con: sdkmanager "build-tools;9.9.9"',
      { missing: ["sdk/build-tools/9.9.9/aapt2"] },
    );
    // Una versión que solo empieza o acaba igual no es la fijada.
    for (const ndk of ["1.2.30", "11.2.3", "1.2"]) {
      const result = await android("sdk", [], { ndk });
      assert.equal(result.status, 1, ndk);
      assert.equal(
        result.stderr,
        `El NDK de ${result.sdk}/ndk/1.2.3 no es la versión fijada (1.2.3).\n`,
      );
    }
  },
);

test(
  "el SDK se toma de ANDROID_HOME, de ANDROID_SDK_ROOT o de la carpeta habitual, y el NDK fijado manda",
  { skip: !POSIX },
  async () => {
    // La carpeta habitual de macOS y la de Linux, que se mira después.
    for (const sdkInHome of ["Library/Android/sdk", "Android/Sdk"]) {
      const home = await android("origen", [], { sdkInHome });
      assert.equal(home.status, 0, home.stderr);
      assert.ok(home.seen.some((line) => line.startsWith(`sdk=${home.sdk} `)));
    }
    // Si están las dos, vale la primera: la segunda, vacía, no serviría.
    const both = await android("origen", [], {
      sdkInHome: "Library/Android/sdk",
      emptyFolders: ["cuenta/Android/Sdk"],
    });
    assert.equal(both.status, 0, both.stderr);
    assert.ok(both.seen.some((line) => line.startsWith(`sdk=${both.sdk} `)));
    // Sin `sha256sum` (macOS), la huella de la APK sale de `shasum` con SHA-256.
    const mac = await android("origen", [], { without: "sha256sum" });
    assert.equal(mac.status, 0, mac.stderr);
    assert.match(
      mac.stdout,
      /\n0000 {2}target\/android\/app\/outputs\/apk\/debug\/app-debug\.apk\n$/,
    );

    const probe = await android("origen");
    const variable = await android("origen", [], {
      env: { ANDROID_HOME: "", ANDROID_SDK_ROOT: probe.sdk },
    });
    assert.equal(variable.status, 0, variable.stderr);
    assert.ok(
      variable.seen.some((line) => line.startsWith(`sdk=${probe.sdk} `)),
    );

    // El NDK de ANDROID_NDK_HOME solo sirve si el fijado no está en el SDK.
    const elsewhere = join(directory, "otro-ndk");
    await mkdir(elsewhere, { recursive: true });
    await writeFile(
      join(elsewhere, "source.properties"),
      "Pkg.Revision = 1.2.3\n",
    );
    const pinned = await android("origen", [], {
      env: { ANDROID_NDK_HOME: elsewhere },
    });
    assert.ok(
      pinned.seen.some((line) => line.includes(`=${pinned.sdk}/ndk/1.2.3/`)),
    );
    const fallback = await android("origen", [], {
      env: { ANDROID_NDK_HOME: elsewhere },
      missing: ["sdk/ndk"],
    });
    assert.equal(fallback.status, 0, fallback.stderr);
    assert.ok(
      fallback.seen.some((line) =>
        line.includes(`=${elsewhere}/toolchains/llvm/`),
      ),
    );
  },
);

test(
  "la APK solo pide la cámara y lleva el núcleo para las tres arquitecturas, o es un fallo",
  { skip: !POSIX },
  async () => {
    for (const permissions of [
      `${CAMERA}\nuses-permission: name='android.permission.INTERNET'`,
      "uses-permission: name='android.permission.INTERNET'",
      "",
    ]) {
      const result = await android("apk", [], {
        env: { FAKE_PERMISSIONS: permissions },
      });
      assert.equal(result.status, 1, permissions);
      assert.equal(
        result.stderr,
        `La APK declara permisos distintos de la cámara:\n${permissions}\n`,
      );
      assert.doesNotMatch(result.stdout, /Permisos de la APK/);
      // No sigue con las arquitecturas.
      assert.equal(result.launched.at(-1), CHECKED[0]);
    }
    for (const [index, library] of LIBRARIES.entries()) {
      const abi = library.split("/")[1];
      const result = await android("apk", [], {
        env: {
          FAKE_LIBRARIES: [
            ...LIBRARIES.filter((_, at) => at !== index),
            `${library}.bak`,
            `assets/${library}`,
          ].join(" "),
        },
      });
      assert.equal(result.status, 1, library);
      assert.equal(result.stderr, `La APK no lleva el núcleo para ${abi}\n`);
      assert.doesNotMatch(result.stdout, /Núcleo en la APK/);
    }
    for (const [missing, file] of [
      ["app", "target/android/app/outputs/apk/debug/app-debug.apk"],
      [
        "test",
        "target/android/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk",
      ],
    ]) {
      const result = await android("apk", [], {
        env: { FAKE_NO_APK: String(missing) },
      });
      assert.equal(result.status, 1, file);
      assert.equal(result.stderr, `Gradle no produjo ${file}\n`);
      assert.equal(result.launched.includes(String(CHECKED[0])), false);
    }
  },
);

test(
  "una compilación que falla detiene el guion ahí, con su estado",
  { skip: !POSIX },
  async () => {
    const root = join(directory, "fallo");
    const steps = BUILD(root);
    assert.equal(steps.length, 2 + 2 * TARGETS.length);
    for (const [index, failing] of steps.entries()) {
      if (index === 0) continue;
      const result = await android("fallo", [], {
        env: { FAKE_FAILS: failing, FAKE_STATUS: "9" },
      });
      assert.equal(result.status, 9, failing);
      assert.deepEqual(result.launched, steps.slice(0, index + 1));
    }
  },
);
