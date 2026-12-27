// `scripts/ios.sh` hasta el xcframework: lo que exige antes de compilar, cómo compila el núcleo
// y qué comprueba de lo empaquetado. Con Xcode y Rust sustituidos (`ios-testing.mjs`); el turno
// y el simulador, en `ios-simulator.test.mjs`.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { CORE, iosWorld } from "./ios-testing.mjs";
import { POSIX } from "./testing.mjs";

/** @type {string} */
let directory;
/** @type {Awaited<ReturnType<typeof iosWorld>>} */
let ios;
before(async () => {
  if (!POSIX) return;
  directory = await realpath(await mkdtemp(join(tmpdir(), "sealedlines-ios-")));
  ios = await iosWorld(directory);
});
after(async () => {
  if (POSIX) await rm(directory, { recursive: true });
});

test(
  "con --core compila el núcleo para el iPhone y el simulador y se queda en el xcframework",
  { skip: !POSIX },
  async () => {
    // Sin simulador no hace falta el proyecto de Xcode ni un tope que Xcode admita.
    const result = await ios("nucleo", ["--core"], {
      limit: "4194304",
      files: { "mobile/ios/SealedLinesVerify.xcodeproj": null },
      env: { IPHONEOS_DEPLOYMENT_TARGET: "12.0" },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, CORE(result.root));
    assert.equal(
      result.stdout,
      [
        "Núcleo Rust para iOS (Xcode 27.3)",
        "SealedLinesCore.xcframework: iPhone (arm64) y simulador (arm64, x86_64), con 2 funciones cada uno",
        "0000  ios-arm64/libSealedLinesCore.a",
        "0000  ios-arm64_x86_64-simulator/libSealedLinesCore.a",
        "",
      ].join("\n"),
    );
  },
);

test(
  "el xcframework lleva las bibliotecas recién compiladas y las cabeceras del repositorio, sin restos",
  { skip: !POSIX },
  async () => {
    const result = await ios("contenido", ["--core"], {
      files: {
        "target/ios/SealedLinesCore.xcframework/ios-arm64/vieja.a": "resto",
        "target/ios/core/device/vieja.a": "resto",
      },
    });
    assert.equal(result.status, 0, result.stderr);
    const framework = join(
      result.root,
      "target/ios/SealedLinesCore.xcframework",
    );
    /** @param {string} file */
    const packed = (file) => readFile(join(framework, file), "utf8");
    // El iPhone lleva su destino; el simulador, los dos suyos fundidos, en su orden.
    assert.equal(
      await packed("ios-arm64/libSealedLinesCore.a"),
      "aarch64-apple-ios",
    );
    assert.equal(
      await packed("ios-arm64_x86_64-simulator/libSealedLinesCore.a"),
      "aarch64-apple-ios-simx86_64-apple-ios",
    );
    for (const slice of ["ios-arm64", "ios-arm64_x86_64-simulator"]) {
      assert.match(
        await packed(`${slice}/Headers/sealedlines.h`),
        /sealedlines_verify/,
      );
      assert.equal(
        await packed(`${slice}/Headers/module.modulemap`),
        "module SealedLinesCore {}\n",
      );
    }
    // Lo de una compilación anterior no queda ni dentro ni al lado.
    assert.equal(existsSync(join(framework, "ios-arm64/vieja.a")), false);
    assert.equal(
      existsSync(join(result.root, "target/ios/core/device/vieja.a")),
      false,
    );
  },
);

test(
  "sin decir otro, el tope por archivo que pide son 64 GiB, y el indicado si se da",
  { skip: !POSIX },
  async () => {
    const usual = await ios("pide", ["--core"]);
    assert.deepEqual(usual.limits, ["67108864"]);
    const given = await ios("pide", ["--core"], {
      env: { SEALEDLINES_FILE_LIMIT_KB: "50331648" },
    });
    assert.deepEqual(given.limits, ["50331648"]);
  },
);

test(
  "sin sha256sum, como en macOS, las huellas del xcframework salen de shasum con SHA-256",
  { skip: !POSIX },
  async () => {
    const result = await ios("huellas", ["--core"], { without: "sha256sum" });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.stdout.split("\n").slice(-3), [
      "0000  ios-arm64/libSealedLinesCore.a",
      "0000  ios-arm64_x86_64-simulator/libSealedLinesCore.a",
      "",
    ]);
  },
);

test(
  "lo que el xcframework lleva se comprueba: archivos, arquitecturas y funciones exportadas",
  { skip: !POSIX },
  async () => {
    /** @param {Record<string, string>} env */
    const broken = async (env) => {
      const result = await ios("roto", ["--core"], { env });
      assert.equal(result.status, 1, JSON.stringify(env));
      assert.doesNotMatch(result.stdout, /SealedLinesCore\.xcframework:/);
      return result.stderr;
    };
    assert.equal(
      await broken({ FAKE_MISSING_FILE: "ios-arm64/sealedlines.h" }),
      "El xcframework no lleva ios-arm64/Headers/sealedlines.h.\n",
    );
    assert.equal(
      await broken({
        FAKE_MISSING_FILE: "ios-arm64_x86_64-simulator/module.modulemap",
      }),
      "El xcframework no lleva ios-arm64_x86_64-simulator/Headers/module.modulemap.\n",
    );
    assert.equal(
      await broken({ FAKE_DEVICE_ARCHS: "arm64 arm64e" }),
      "ios-arm64 lleva otras arquitecturas: arm64 arm64e\n",
    );
    assert.equal(
      await broken({ FAKE_SIMULATOR_ARCHS: "arm64" }),
      "ios-arm64_x86_64-simulator lleva otras arquitecturas: arm64\n",
    );
    assert.equal(
      await broken({ FAKE_MISSING_ARCH: "x86_64" }),
      "ios-arm64_x86_64-simulator no lleva la arquitectura x86_64.\n",
    );
    // Una función de más o de menos que las que declara la cabecera es un fallo.
    assert.equal(
      await broken({ FAKE_EXPORTS: "sealedlines_verify" }),
      "ios-arm64 (arm64) no exporta lo que declara la cabecera:\nsealedlines_verify\n",
    );
    assert.equal(
      await broken({
        FAKE_EXPORTS: "sealedlines_release sealedlines_verify sealedlines_x",
      }),
      "ios-arm64 (arm64) no exporta lo que declara la cabecera:\nsealedlines_release\nsealedlines_verify\nsealedlines_x\n",
    );
    const empty = await ios("sin-cabecera", ["--core"], {
      files: { "mobile/ios/Core/sealedlines.h": "static int interna(void);\n" },
    });
    assert.equal(empty.status, 1);
    assert.equal(
      empty.stderr,
      "No se leyó ninguna función de mobile/ios/Core/sealedlines.h.\n",
    );
  },
);

test(
  "una compilación del núcleo que falla detiene el guion ahí",
  { skip: !POSIX },
  async () => {
    const root = join(directory, "fallo");
    for (const [index, failing] of CORE(root).entries()) {
      const result = await ios("fallo", ["--core"], {
        env: { FAKE_FAILS: failing, FAKE_STATUS: "9" },
      });
      assert.equal(result.status, 9, failing);
      assert.deepEqual(result.launched, CORE(root).slice(0, index + 1));
    }
  },
);

test(
  "sin macOS, sin una herramienta o sin un Xcode que sirva no compila nada",
  { skip: !POSIX },
  async () => {
    /**
     * @param {string} message
     * @param {Parameters<typeof ios>[2]} options
     * @param {string[]} [args]
     */
    const refused = async (message, options, args = ["--core"]) => {
      const result = await ios("requisitos", args, options);
      assert.equal(result.status, 1, message);
      assert.equal(result.stderr, `${message}\n`);
      assert.equal(result.stdout, "");
      assert.deepEqual(result.launched, []);
    };
    await refused(
      "El verificador de iOS solo se compila en macOS con Xcode (este sistema es Linux).",
      { env: { FAKE_SYSTEM: "Linux" } },
    );
    for (const tool of [
      "xcodebuild",
      "xcrun",
      "lipo",
      "nm",
      "rustup",
      "cargo",
      "lockf",
    ])
      await refused(
        `Falta ${tool}. Hacen falta Xcode (con sus herramientas de línea de órdenes) y rustup.`,
        { without: tool },
      );
    await refused(
      "No hay un Xcode activo. Instálalo y elígelo con: sudo xcode-select -s /Applications/Xcode.app",
      { env: { FAKE_XCODE: "" } },
    );
    await refused("Hace falta Xcode 27 o posterior (instalado: 26.9).", {
      env: { FAKE_XCODE: "26.9" },
    });
    await refused(
      "No existe mobile/ios/SealedLinesVerify.xcodeproj. Para compilar solo el núcleo: sh scripts/ios.sh --core",
      { files: { "mobile/ios/SealedLinesVerify.xcodeproj": null } },
      [],
    );
    // La versión mayor exacta ya sirve, y una posterior también.
    for (const xcode of ["27.0", "28.1"]) {
      const result = await ios("requisitos", ["--core"], {
        env: { FAKE_XCODE: xcode },
      });
      assert.equal(result.status, 0, result.stderr);
    }
    const usage = await ios("requisitos", ["--core", "--todo"]);
    assert.equal(usage.status, 2);
    assert.equal(usage.stderr, "Uso: sh scripts/ios.sh [--core]\n");
    assert.deepEqual(usage.launched, []);
  },
);

test(
  "con un tope por archivo menor de 48 GiB no arranca Xcode; el núcleo solo sí compila",
  { skip: !POSIX },
  async () => {
    const GIB48 = 48 * 1024 * 1024;
    const low = await ios("tope", [], { limit: String(GIB48 - 1) });
    assert.equal(low.status, 1);
    assert.equal(
      low.stderr,
      `Con un tope de tamaño por archivo menor de 48 GiB (hay ${GIB48 - 1} KiB) Xcode no compila. Quita SEALEDLINES_FILE_LIMIT_KB o súbelo.\n`,
    );
    assert.deepEqual(low.launched, []);
    for (const limit of [String(GIB48), "unlimited"]) {
      const enough = await ios("tope", [], { limit });
      assert.equal(enough.status, 0, `${limit}: ${enough.stderr}`);
    }
    const core = await ios("tope", ["--core"], { limit: "1024" });
    assert.equal(core.status, 0, core.stderr);
  },
);
