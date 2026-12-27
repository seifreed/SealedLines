import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { run } from "./lib/process.mjs";
import { POSIX, fakeCommands, isolatedCommands } from "./testing.mjs";

const SCRIPT = fileURLToPath(new URL("linux-container.sh", import.meta.url));
// Ni Git ni Docker de verdad: la prueba mira qué hace el guion en este equipo, no el contenedor.
const GIT = `
printf '%s\\n' "git $*" >>"$FAKE_OUT/git"
case "$1" in
  diff) case "$*" in *--cached*) exit "\${FAKE_STAGED:-0}" ;; *) exit "\${FAKE_DIRTY:-0}" ;; esac ;;
  archive) printf 'fuentes sintéticas' ;;
  rev-parse) printf '%s\\n' 0123abc ;;
  show) printf '%s\\n' 1700000000 ;;
esac`;
// El contenedor sustituto anota cómo lo lanzan y qué recibe, deja la evidencia que se le pida
// y, si se le indica, envía TERM al guion que lo lanzó.
const DOCKER = `
cat >"$FAKE_OUT/guion-del-contenedor"
printf '%s\\n' "$@" >"$FAKE_OUT/argumentos"
for argument in "$@"; do
  case "$argument" in *:/snapshot:ro) snapshot=\${argument%:/snapshot:ro} ;; esac
done
printf '%s' "$snapshot" >"$FAKE_OUT/snapshot"
cat "$snapshot/source.tar" >"$FAKE_OUT/fuentes"
ulimit -f >"$FAKE_OUT/tope"
cd artifacts/linux
if [ "\${FAKE_EVIDENCE:-buena}" != ausente ]; then
  printf 'paquete sintético' >sealedlines.deb
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum ./sealedlines.deb >SHA256SUMS
  else
    shasum -a 256 ./sealedlines.deb >SHA256SUMS
  fi
fi
[ "\${FAKE_EVIDENCE:-buena}" != alterada ] || printf 'otro' >sealedlines.deb
[ -z "\${FAKE_SIGNAL:-}" ] || kill -TERM "$PPID"
exit "\${FAKE_STATUS:-0}"`;

/** @type {string} */
let directory;
/** @type {string} */
let path;
before(async () => {
  directory = await mkdtemp(join(tmpdir(), "sealedlines-container-"));
  path = await fakeCommands(join(directory, "bin"), {
    git: GIT,
    docker: DOCKER,
  });
});
after(() => rm(directory, { recursive: true }));

/**
 * Lanza el guion en una carpeta de trabajo nueva, con evidencia de una ejecución anterior.
 * @param {string} name
 * @param {Record<string, string>} [extra]
 */
async function container(name, extra = {}) {
  const work = join(directory, name);
  const out = join(work, "sustitutos");
  await mkdir(join(work, "artifacts/linux"), { recursive: true });
  await mkdir(out);
  await writeFile(join(work, "artifacts/linux/anterior.deb"), "anterior");
  /** @type {NodeJS.ProcessEnv} */
  const env = { ...process.env, PATH: path, FAKE_OUT: out, ...extra };
  if (!("SEALEDLINES_FILE_LIMIT_KB" in extra))
    delete env.SEALEDLINES_FILE_LIMIT_KB;
  const result = run("sh", [SCRIPT], { cwd: work, env });
  /** @param {string} file */
  const left = (file) => readFile(join(out, file), "utf8");
  return { ...result, work, out, left };
}

test(
  "lanza el contenedor con el snapshot del commit y exige la evidencia con su suma",
  { skip: !POSIX },
  async () => {
    const result = await container("bien");
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /sealedlines\.deb: OK/);
    const args = (await result.left("argumentos")).split("\n");
    for (const expected of [
      "run",
      "--rm",
      "SEALEDLINES_REVISION=0123abc",
      "SOURCE_DATE_EPOCH=1700000000",
      "SEALEDLINES_SOURCE_DIRTY=false",
      "ubuntu:26.04",
    ])
      assert.ok(args.includes(expected), expected);
    // La orden entera, con sus límites de memoria y de procesadores: lo que varía de una
    // ejecución a otra (proceso, temporal, carpeta y usuario) se comprueba aparte.
    const snapshot = await result.left("snapshot");
    const uid = run("id", ["-u"]).stdout.trim();
    assert.deepEqual(
      args
        .join(" ")
        .replace(/sealedlines-linux-\d+ /, "sealedlines-linux-PID ")
        .trim(),
      [
        "run -i --rm --name sealedlines-linux-PID --memory=6g --cpus=4",
        `-v ${snapshot}:/snapshot:ro`,
        `-v ${args.find((argument) => argument.endsWith(":/evidence"))}`,
        "-v sealedlines-linux-cargo:/cargo -v sealedlines-linux-target:/work/target",
        `-e SEALEDLINES_HOST_UID=${uid}`,
        "-e SEALEDLINES_REVISION=0123abc -e SOURCE_DATE_EPOCH=1700000000",
        "-e SEALEDLINES_SOURCE_DIRTY=false -e CARGO_BUILD_JOBS=2 -e CI=true",
        "ubuntu:26.04 bash -se",
      ].join(" "),
    );
    assert.match(uid, /^\d+$/);
    // Lo que pregunta a Git: sin cambios en el árbol ni preparados, y el commit con su fecha.
    assert.deepEqual((await result.left("git")).trim().split("\n"), [
      "git diff --quiet",
      "git diff --cached --quiet",
      "git archive HEAD",
      "git rev-parse HEAD",
      "git show -s --format=%ct HEAD",
    ]);
    // La evidencia sale a la carpeta de quien lanza el guion.
    assert.ok(args.some((a) => a.endsWith("/bien/artifacts/linux:/evidence")));
    assert.equal(await result.left("fuentes"), "fuentes sintéticas");
    // El guion del contenedor llega entero por la entrada estándar, con su propio tope.
    const script = await result.left("guion-del-contenedor");
    assert.match(script, /\ncd \/work\n(#.*\n)*\. scripts\/file-limit\.sh\n/);
    assert.match(script, /\nmain <\/dev\/null\nexit\n$/);
    // La evidencia anterior no pasa por la de esta ejecución, y el snapshot no queda.
    assert.equal(
      existsSync(join(result.work, "artifacts/linux/anterior.deb")),
      false,
    );
    assert.equal(existsSync(await result.left("snapshot")), false);
  },
);

test(
  "lo que lanza en este equipo lleva el tope de tamaño por archivo",
  { skip: !POSIX },
  async () => {
    const result = await container("tope", {
      SEALEDLINES_FILE_LIMIT_KB: "2048",
    });
    assert.equal(result.status, 0, result.stderr);
    // Como mucho el indicado: el sustituto puede contar en bloques mayores que el guion.
    const limit = Number((await result.left("tope")).trim());
    assert.ok(limit > 0 && limit <= 2048, String(limit));
  },
);

test("con cambios sin confirmar no lanza nada", { skip: !POSIX }, async () => {
  // Preparados para confirmar y sin tocar el árbol, también.
  const staged = await container("preparados", { FAKE_STAGED: "1" });
  assert.equal(staged.status, 1);
  assert.match(staged.stderr, /Confirma los cambios/);
  assert.equal(existsSync(join(staged.out, "argumentos")), false);
  const result = await container("cambios", { FAKE_DIRTY: "1" });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Confirma los cambios/);
  assert.equal(existsSync(join(result.out, "argumentos")), false);
  // Tampoco toca la evidencia que hubiera.
  assert.ok(existsSync(join(result.work, "artifacts/linux/anterior.deb")));
});

test(
  "un contenedor que falla, o que no deja evidencia que cuadre, es un fallo",
  { skip: !POSIX },
  async () => {
    const failed = await container("fallo", { FAKE_STATUS: "7" });
    assert.equal(failed.status, 7);
    assert.doesNotMatch(failed.stdout, /OK/);
    assert.equal(existsSync(await failed.left("snapshot")), false);
    for (const evidence of ["ausente", "alterada"]) {
      const result = await container(evidence, { FAKE_EVIDENCE: evidence });
      assert.notEqual(result.status, 0, evidence);
    }
  },
);

test(
  "una señal detiene el guion aunque el contenedor termine bien, y borra el snapshot",
  { skip: !POSIX },
  async () => {
    const result = await container("senal", { FAKE_SIGNAL: "1" });
    assert.equal(result.status, 1);
    // No sigue hasta dar la evidencia por comprobada.
    assert.doesNotMatch(result.stdout, /OK/);
    assert.equal(existsSync(await result.left("snapshot")), false);
  },
);

// Las dos herramientas de huellas, sustituidas por otras que anotan cómo las llaman y hacen la
// comprobación de verdad con la que tenga el equipo.
const REAL_SUM = `if command -v sha256sum >/dev/null 2>&1; then exec sha256sum "$@"; else exec shasum -a 256 "$@"; fi`;
const SUMS = {
  sha256sum: `printf '%s\\n' "sha256sum $*" >>"$FAKE_OUT/huellas"\nPATH=$REAL_PATH\n${REAL_SUM}`,
  shasum: `printf '%s\\n' "shasum $*" >>"$FAKE_OUT/huellas"\n[ "$1 $2" = "-a 256" ] || exit 1\nshift 2\nPATH=$REAL_PATH\n${REAL_SUM}`,
};
const MKTEMP =
  'mkdir "$FAKE_OUT/snapshot" && printf "%s\\n" "$FAKE_OUT/snapshot"';
const NEEDED = ["sh", "dirname", "rm", "mkdir", "id", "cat"];

test(
  "la evidencia se comprueba estrictamente con sha256sum, o con shasum de 256 bits donde no lo hay",
  { skip: !POSIX },
  async () => {
    /** @type {[string, Record<string, string>, string][]} */
    const worlds = [
      [
        "sha256sum",
        { mktemp: MKTEMP, sha256sum: SUMS.sha256sum },
        "sha256sum --check --strict SHA256SUMS",
      ],
      [
        "shasum",
        { mktemp: MKTEMP, shasum: SUMS.shasum },
        "shasum -a 256 --check --strict SHA256SUMS",
      ],
    ];
    for (const [tool, fake, expected] of worlds) {
      const only = await isolatedCommands(
        join(directory, `bin-${tool}`),
        { git: GIT, docker: DOCKER, ...fake },
        NEEDED,
      );
      const env = { PATH: only, REAL_PATH: process.env.PATH ?? "" };
      const result = await container(`con-${tool}`, env);
      assert.equal(result.status, 0, result.stderr);
      // La última llamada es la del guion; las anteriores, las del contenedor sustituto.
      assert.equal(
        (await result.left("huellas")).trim().split("\n").at(-1),
        expected,
      );
      const altered = await container(`alterada-${tool}`, {
        ...env,
        FAKE_EVIDENCE: "alterada",
      });
      assert.notEqual(altered.status, 0, tool);
    }
  },
);
