// Guiones que preparan un ejecutor de GitHub (`android-sdk.sh`, `recipe-tools.sh` y
// `windows-perl.sh`), en un repositorio sintético y con las herramientas del ejecutor
// sustituidas: nada se descarga ni se instala. Se prueba qué piden, en qué orden y que una huella
// o una versión que no cuadra detiene el guion antes de usar lo descargado.
import assert from "node:assert/strict";
import {
  chmod,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { run } from "./lib/process.mjs";
import {
  POSIX,
  fakeCommands,
  logged,
  recorded,
  stagedRepository,
} from "./testing.mjs";

const GRADLE = [
  "sealedlines.ndk=1.2.3",
  "sealedlines.compileSdk=40",
  "sealedlines.compileSdkMinor=1",
  "sealedlines.buildTools=9.9.9",
  "sealedlines.java=21",
  "",
].join("\n");
const TOOLS = [
  "shellcheck=0.1.2",
  "shellcheck-linux-x86_64-sha256=aaaa",
  "actionlint=3.4.5",
  "actionlint-linux-amd64-sha256=bbbb",
  "strawberryperl=5.40.1.2",
  "",
].join("\n");
// `curl` deja el archivo que le piden; `sha256sum` anota la huella que se le da a comprobar.
const CURL = recorded(
  "curl",
  'for last in "$@"; do :; done\nprintf descargado >"${last##*/}"',
);
const SHA256SUM = `printf '%s\\n' "sha256sum $* <$(cat "$3")>" >>"$FAKE_LOG"
[ "$(cat "$3")" != "\${FAKE_FAILS:-}" ] || exit 1`;
// El Perl del ejecutor: contesta su versión y anota la comprobación del módulo.
const PERL = `#!/bin/sh
${recorded("perl", 'case "$1" in -e) printf %s "${FAKE_PERL:-5.40.1}" ;; esac')}
`;
const CHOCO = recorded(
  "choco",
  'mkdir -p C:/Strawberry/perl/bin && cp "$FAKE_PERL_FILE" C:/Strawberry/perl/bin/perl.exe',
);

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-runner-"));
  path = await fakeCommands(join(directory, "bin"), {
    curl: CURL,
    sha256sum: SHA256SUM,
    tar: recorded("tar"),
    sudo: recorded("sudo"),
    choco: CHOCO,
  });
  await writeFile(join(directory, "perl.exe"), PERL);
  await chmod(join(directory, "perl.exe"), 0o755);
});
after(() => rm(directory, { recursive: true }));

/**
 * Lanza un guion en un repositorio sintético recién hecho, como en un ejecutor.
 * @param {string} name
 * @param {string[]} order Guion, desde la raíz, y sus argumentos.
 * @param {{ env?: Record<string, string>, files?: Record<string, string> }} [options]
 */
async function runner(name, [script, ...args], { env = {}, files = {} } = {}) {
  const root = join(directory, name);
  await rm(root, { recursive: true, force: true });
  await stagedRepository(root, {
    "mobile/android/gradle.properties": GRADLE,
    "scripts/tools.properties": TOOLS,
    ...files,
  });
  for (const file of Object.keys(files))
    if (!file.endsWith(".properties")) await chmod(join(root, file), 0o755);
  const log = join(root, "lanzado.log");
  const exported = join(root, "github.env");
  const sdk = join(root, "sdk");
  await mkdir(join(sdk, "cmdline-tools/latest/bin"), { recursive: true });
  await fakeCommands(join(sdk, "cmdline-tools/latest/bin"), {
    // Lee una línea de las que `yes` le da, como quien acepta una licencia, y termina.
    sdkmanager: `read -r _ || :\n${recorded("sdkmanager")}`,
  });
  const result = run("sh", [`${root}/${script}`, ...args], {
    cwd: directory,
    env: {
      PATH: path,
      FAKE_LOG: log,
      FAKE_PERL_FILE: join(directory, "perl.exe"),
      GITHUB_ENV: exported,
      ANDROID_HOME: sdk,
      RUNNER_TEMP: join(root, "temporal"),
      ...env,
    },
  });
  return {
    ...result,
    root,
    launched: await logged(log),
    exported: await readFile(exported, "utf8").catch(() => ""),
  };
}

const SDK = "sdkmanager ndk;1.2.3 platforms;android-40.1 build-tools;9.9.9";

test(
  "android-sdk instala el NDK, la plataforma y las build-tools fijados y exporta el JDK fijado",
  { skip: !POSIX },
  async () => {
    const java = {
      JAVA_HOME_21_X64: "/opt/jdk-21",
      JAVA_HOME_17_X64: "/opt/17",
    };
    const result = await runner("android", ["scripts/android-sdk.sh"], {
      env: java,
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, ["sdkmanager --licenses", SDK]);
    assert.equal(result.exported, "JAVA_HOME=/opt/jdk-21\n");

    // Una licencia que no se acepta no detiene ahí: falla la instalación, y esa sí.
    const licenses = await runner("android", ["scripts/android-sdk.sh"], {
      env: { ...java, FAKE_FAILS: "sdkmanager --licenses" },
    });
    assert.equal(licenses.status, 0, licenses.stderr);
    assert.deepEqual(licenses.launched, ["sdkmanager --licenses", SDK]);
    const failed = await runner("android", ["scripts/android-sdk.sh"], {
      env: { ...java, FAKE_FAILS: SDK, FAKE_STATUS: "3" },
    });
    assert.equal(failed.status, 3);
    assert.equal(failed.exported, "");
  },
);

test(
  "android-sdk no exporta un JDK que el ejecutor no trae ni una versión que no es un número",
  { skip: !POSIX },
  async () => {
    const missing = await runner("android", ["scripts/android-sdk.sh"], {
      env: { JAVA_HOME_17_X64: "/opt/17" },
    });
    assert.equal(missing.status, 1);
    assert.equal(missing.stderr, "El ejecutor no define JAVA_HOME_21_X64.\n");
    assert.equal(missing.exported, "");
    // Una versión de dos cifras con un cero es un número.
    const ten = await runner("android", ["scripts/android-sdk.sh"], {
      env: { JAVA_HOME_10_X64: "/opt/jdk-10" },
      files: {
        "mobile/android/gradle.properties": GRADLE.replace(
          "java=21",
          "java=10",
        ),
      },
    });
    assert.equal(ten.status, 0, ten.stderr);
    assert.equal(ten.exported, "JAVA_HOME=/opt/jdk-10\n");
    for (const java of ["21a", "1.8", "x"]) {
      const wrong = await runner("android", ["scripts/android-sdk.sh"], {
        env: { JAVA_HOME_21_X64: "/opt/jdk-21" },
        files: {
          "mobile/android/gradle.properties": GRADLE.replace(
            "java=21",
            `java=${java}`,
          ),
        },
      });
      assert.equal(wrong.status, 1, java);
      assert.equal(
        wrong.stderr,
        "La versión de Java fijada no es un número.\n",
      );
      assert.equal(wrong.exported, "");
    }
    const usage = await runner("android", ["scripts/android-sdk.sh", "x"]);
    assert.equal(usage.status, 2);
    assert.equal(usage.stderr, "Uso: sh scripts/android-sdk.sh\n");
    assert.deepEqual(usage.launched, []);
  },
);

const LINUX = { RUNNER_OS: "Linux", RUNNER_ARCH: "X64" };
const SHELLCHECK = "shellcheck-v0.1.2.linux.x86_64.tar.xz";
const ACTIONLINT = "actionlint_3.4.5_linux_amd64.tar.gz";
const DOWNLOADED = [
  `curl --proto =https --tlsv1.2 -fsSLO https://github.com/koalaman/shellcheck/releases/download/v0.1.2/${SHELLCHECK}`,
  `sha256sum --check --strict ${SHELLCHECK}.sha256 <aaaa  ${SHELLCHECK}>`,
  `tar -xJf ${SHELLCHECK} --strip-components=1 shellcheck-v0.1.2/shellcheck`,
  `curl --proto =https --tlsv1.2 -fsSLO https://github.com/rhysd/actionlint/releases/download/v3.4.5/${ACTIONLINT}`,
  `sha256sum --check --strict ${ACTIONLINT}.sha256 <bbbb  ${ACTIONLINT}>`,
  `tar -xzf ${ACTIONLINT} actionlint`,
  "sudo install -m 0755 shellcheck actionlint /usr/local/bin/",
];

test(
  "recipe-tools descarga ShellCheck y actionlint fijados y comprueba cada huella antes de extraer",
  { skip: !POSIX },
  async () => {
    const result = await runner("recetas", ["scripts/recipe-tools.sh"], {
      env: LINUX,
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, DOWNLOADED);
    // Trabaja en la carpeta temporal del ejecutor, no en el repositorio.
    assert.equal(
      await readFile(
        join(result.root, "temporal/recipe-tools", SHELLCHECK),
        "utf8",
      ),
      "descargado",
    );

    // Una huella que no cuadra detiene el guion antes de extraer ese archivo, y nada se instala.
    for (const { line, reached } of [
      { line: `aaaa  ${SHELLCHECK}`, reached: 2 },
      { line: `bbbb  ${ACTIONLINT}`, reached: 5 },
    ]) {
      const tampered = await runner("recetas", ["scripts/recipe-tools.sh"], {
        env: { ...LINUX, FAKE_FAILS: line },
      });
      assert.equal(tampered.status, 1, line);
      assert.deepEqual(tampered.launched, DOWNLOADED.slice(0, reached));
    }
    // Y una descarga o una extracción que falla, también.
    for (const index of [0, 2, 3, 5, 6]) {
      const failed = await runner("recetas", ["scripts/recipe-tools.sh"], {
        env: {
          ...LINUX,
          FAKE_FAILS: DOWNLOADED[index] ?? "",
          FAKE_STATUS: "5",
        },
      });
      assert.equal(failed.status, 5, DOWNLOADED[index]);
      assert.deepEqual(failed.launched, DOWNLOADED.slice(0, index + 1));
    }
  },
);

test(
  "recipe-tools solo está fijado para Linux x64: en otro ejecutor no descarga nada",
  { skip: !POSIX },
  async () => {
    for (const env of [
      { RUNNER_OS: "Linux", RUNNER_ARCH: "ARM64" },
      { RUNNER_OS: "macOS", RUNNER_ARCH: "X64" },
    ]) {
      const result = await runner("recetas", ["scripts/recipe-tools.sh"], {
        env,
      });
      assert.equal(result.status, 1);
      assert.equal(
        result.stderr,
        "Estas herramientas solo están fijadas para Linux x64.\n",
      );
      assert.deepEqual(result.launched, []);
    }
    const usage = await runner("recetas", ["scripts/recipe-tools.sh", "x"], {
      env: LINUX,
    });
    assert.equal(usage.status, 2);
    assert.equal(usage.stderr, "Uso: sh scripts/recipe-tools.sh\n");
    assert.deepEqual(usage.launched, []);
  },
);

// En Windows la ruta es absoluta; en las pruebas el guion la busca desde la raíz sintética.
const PERL_PATH = "C:/Strawberry/perl/bin/perl.exe";
const MODULE = "perl -MLocale::Maketext::Simple -e1";
const VERSION = 'perl -e printf "%vd", $^V';

test(
  "windows-perl usa el Strawberry Perl del ejecutor y deja escrito cuál es",
  { skip: !POSIX },
  async () => {
    const present = { [PERL_PATH]: PERL };
    const result = await runner("perl", ["scripts/windows-perl.sh"], {
      files: present,
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [MODULE, VERSION]);
    assert.equal(
      result.stdout,
      `Perl para OpenSSL: ${PERL_PATH}, versión 5.40.1 (imagen del ejecutor)\n`,
    );
    assert.equal(result.exported, `OPENSSL_SRC_PERL=${PERL_PATH}\n`);

    // Otra versión que la fijada se usa igual, con un aviso en el registro del trabajo.
    for (const found of ["5.40.2", "5.4", "15.40.1"]) {
      const other = await runner("perl", ["scripts/windows-perl.sh"], {
        files: present,
        env: { FAKE_PERL: found },
      });
      assert.equal(other.status, 0, other.stderr);
      assert.equal(
        other.stdout,
        `Perl para OpenSSL: ${PERL_PATH}, versión ${found} (imagen del ejecutor)\n` +
          `::notice::El Perl del ejecutor es ${found}; scripts/tools.properties fija strawberryperl 5.40.1.2.\n`,
      );
      assert.equal(other.exported, `OPENSSL_SRC_PERL=${PERL_PATH}\n`);
    }
    // Un Perl sin los módulos que usa OpenSSL no se da por bueno.
    const bare = await runner("perl", ["scripts/windows-perl.sh"], {
      files: present,
      env: { FAKE_FAILS: MODULE, FAKE_STATUS: "2" },
    });
    assert.equal(bare.status, 2);
    assert.equal(bare.exported, "");
  },
);

test(
  "windows-perl instala con Chocolatey la versión fijada si el ejecutor no trae Perl",
  { skip: !POSIX },
  async () => {
    const install =
      "choco install strawberryperl --version 5.40.1.2 --no-progress -y";
    const result = await runner("sin-perl", ["scripts/windows-perl.sh"]);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(result.launched, [install, MODULE, VERSION]);
    assert.equal(
      result.stdout,
      `Perl para OpenSSL: ${PERL_PATH}, versión 5.40.1 (Chocolatey, strawberryperl 5.40.1.2)\n`,
    );
    assert.equal(result.exported, `OPENSSL_SRC_PERL=${PERL_PATH}\n`);
    const failed = await runner("sin-perl", ["scripts/windows-perl.sh"], {
      env: { FAKE_FAILS: install, FAKE_STATUS: "4" },
    });
    assert.equal(failed.status, 4);
    assert.equal(failed.exported, "");
    const usage = await runner("sin-perl", ["scripts/windows-perl.sh", "x"]);
    assert.equal(usage.status, 2);
    assert.equal(usage.stderr, "Uso: sh scripts/windows-perl.sh\n");
    assert.deepEqual(usage.launched, []);
    // El archivo de pruebas no deja nada fuera de su carpeta.
    assert.equal(dirname(result.root), directory);
  },
);
