// La orden `scripts/ios-strings.mjs` sobre un repositorio de ensayo: qué lee, qué escribe y qué
// dice, línea a línea. Los catálogos reales de `mobile/` solo se leen.
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  formatCatalog,
  infoPlist,
  LANGUAGES,
  localizable,
} from "./ios-strings-catalog.mjs";
import {
  INFO_PLIST,
  LOCALIZABLE,
  main,
  readLanguages,
} from "./ios-strings.mjs";
import { run } from "./lib/process.mjs";

const SCRIPT = fileURLToPath(new URL("ios-strings.mjs", import.meta.url));
const REPOSITORY = fileURLToPath(new URL("..", import.meta.url));
const ANDROID = "mobile/android/app/src/main/res";
const IOS = "mobile/ios/SealedLinesVerify/Resources/Localization";
const AGAIN =
  "Idiomas de iOS: no coinciden con los de Android. `node scripts/ios-strings.mjs --write` los deriva de nuevo.";
const FOLDERS =
  "values, values-b+ca+Latn+valencia, values-ca, values-en, values-eu, values-gl, values-oc";

/**
 * `strings.xml` de un idioma del ensayo.
 * @param {string} id
 */
const strings = (id) =>
  [
    "<resources>",
    id === "es"
      ? '<string name="app_name" translatable="false">App</string>'
      : "",
    `<string name="scan_codes">Leer ${id}</string>`,
    `<string name="scan_hint">Apunta ${id}. No se guarda ${id}.</string>`,
    `<plurals name="count"><item quantity="other">%1$d de ${id}</item></plurals>`,
    "</resources>",
  ].join("\n");

/** @type {string} */
let base;
let count = 0;
before(async () => {
  base = await mkdtemp(join(tmpdir(), "sealedlines-ios-strings-command-"));
});
after(() => rm(base, { recursive: true, force: true }));

/** Repositorio de ensayo con los siete idiomas de Android y la carpeta de iOS vacía. */
async function repository() {
  count += 1;
  const root = join(base, String(count));
  for (const [id, folder] of Object.entries(LANGUAGES)) {
    await mkdir(join(root, ANDROID, folder), { recursive: true });
    await writeFile(join(root, ANDROID, folder, "strings.xml"), strings(id));
  }
  // Lo que no es el `strings.xml` de una carpeta de idioma no cuenta.
  await mkdir(join(root, ANDROID, "values", "otros"));
  await writeFile(join(root, ANDROID, "values", "otros", "strings.xml"), "");
  await writeFile(join(root, ANDROID, "values", "colors.xml"), "<resources/>");
  await mkdir(join(root, IOS), { recursive: true });
  return root;
}

/**
 * Ejecuta `main` y recoge lo que escribe.
 * @param {string[]} args
 * @param {string} root
 */
async function recorded(args, root) {
  const { log, error } = console;
  /** @type {string[]} */
  const out = [];
  /** @type {string[]} */
  const err = [];
  console.log = (/** @type {unknown} */ line) => void out.push(String(line));
  console.error = (/** @type {unknown} */ line) => void err.push(String(line));
  try {
    return { status: await main(args, root), out, err };
  } finally {
    Object.assign(console, { log, error });
  }
}

test("los idiomas se leen de la carpeta de cada uno, con la ruta con la que se citan", async () => {
  const languages = await readLanguages(await repository());
  assert.deepEqual([...languages.keys()], Object.keys(LANGUAGES));
  assert.deepEqual(
    [...languages.values()].map(({ file }) => file),
    Object.values(LANGUAGES).map(
      (folder) => `${ANDROID}/${folder}/strings.xml`,
    ),
  );
  assert.deepEqual(languages.get("eu")?.resources.get("scan_codes"), {
    translatable: true,
    text: "Leer eu",
  });
});

test("sin catálogos la orden nombra los dos que faltan; con --write los deja como los deriva", async () => {
  const root = await repository();
  assert.deepEqual(await recorded([], root), {
    status: 1,
    out: [],
    err: [
      `${IOS}/Localizable.xcstrings: no existe`,
      `${IOS}/InfoPlist.xcstrings: no existe`,
      AGAIN,
    ],
  });
  assert.deepEqual(await recorded(["--write"], root), {
    status: 0,
    out: ["Idiomas de iOS: 7 idiomas y 4 claves, escritos a partir de Android"],
    err: [],
  });
  const languages = await readLanguages(root);
  assert.equal(
    await readFile(join(root, IOS, LOCALIZABLE), "utf8"),
    formatCatalog(localizable(languages)),
  );
  assert.equal(
    await readFile(join(root, IOS, INFO_PLIST), "utf8"),
    formatCatalog(infoPlist(languages)),
  );
  assert.deepEqual(await recorded([], root), {
    status: 0,
    out: ["Idiomas de iOS: 7 idiomas y 4 claves, iguales que en Android"],
    err: [],
  });
});

test("cada catálogo se compara con el suyo y la diferencia lleva su nombre", async () => {
  const root = await repository();
  assert.equal((await recorded(["--write"], root)).status, 0);
  const file = join(root, IOS, INFO_PLIST);
  const written = await readFile(file, "utf8");
  await writeFile(file, written.replace("Leer gl. No", "Ler gl. Non"));
  assert.deepEqual(await recorded([], root), {
    status: 1,
    out: [],
    err: [
      "InfoPlist.xcstrings: NSCameraUsageDescription › gl: el texto es «Ler gl. Non se guarda gl.» y en Android, «Leer gl. No se guarda gl.»",
      AGAIN,
    ],
  });
  await writeFile(file, "[");
  assert.deepEqual((await recorded([], root)).err, [
    "InfoPlist.xcstrings: JSON no válido",
    AGAIN,
  ]);
  // Lo que falta en un catálogo no impide comparar el otro.
  await writeFile(file, written.replace("Leer gl. No", "Ler gl. Non"));
  await rm(join(root, IOS, LOCALIZABLE));
  assert.deepEqual((await recorded([], root)).err, [
    `${IOS}/Localizable.xcstrings: no existe`,
    "InfoPlist.xcstrings: NSCameraUsageDescription › gl: el texto es «Ler gl. Non se guarda gl.» y en Android, «Leer gl. No se guarda gl.»",
    AGAIN,
  ]);
});

test("un texto de Android que no se entiende detiene la orden con su ruta y su clave", async () => {
  const root = await repository();
  const file = join(root, ANDROID, "values-eu", "strings.xml");
  await writeFile(file, strings("eu").replace("Leer eu", "Leer l'eu"));
  assert.deepEqual(await recorded(["--write"], root), {
    status: 1,
    out: [],
    err: [
      `${ANDROID}/values-eu/strings.xml: «scan_codes»: lleva comillas sin barra`,
      AGAIN,
    ],
  });
});

test("un idioma de más o de menos en Android detiene la orden nombrando las carpetas", async () => {
  const root = await repository();
  await mkdir(join(root, ANDROID, "values-fr"));
  await writeFile(
    join(root, ANDROID, "values-fr", "strings.xml"),
    strings("fr"),
  );
  const extra = FOLDERS.replace("values-eu,", "values-eu, values-fr,");
  assert.deepEqual((await recorded([], root)).err, [
    `Android publica ${extra} e iOS espera ${FOLDERS}.`,
    AGAIN,
  ]);
  await rm(join(root, ANDROID, "values-fr"), { recursive: true });
  await rm(join(root, ANDROID, "values-oc"), { recursive: true });
  assert.deepEqual((await recorded([], root)).err, [
    `Android publica ${FOLDERS.replace(", values-oc", "")} e iOS espera ${FOLDERS}.`,
    AGAIN,
  ]);
});

test("la orden solo admite --write", async () => {
  const root = await repository();
  for (const args of [["--otra"], ["--write=sí"], ["suelto"]])
    assert.deepEqual(await recorded(args, root), {
      status: 2,
      out: [],
      err: ["Uso: ios-strings.mjs [--write]"],
    });
});

test("lanzada como orden trabaja en la carpeta actual y recibe sus opciones", async () => {
  const root = await repository();
  const written = run(process.execPath, [SCRIPT, "--write"], { cwd: root });
  assert.deepEqual(
    [written.status, written.stdout, written.stderr],
    [
      0,
      "Idiomas de iOS: 7 idiomas y 4 claves, escritos a partir de Android\n",
      "",
    ],
  );
  const compared = run(process.execPath, [SCRIPT], { cwd: root });
  assert.deepEqual(
    [compared.status, compared.stdout, compared.stderr],
    [0, "Idiomas de iOS: 7 idiomas y 4 claves, iguales que en Android\n", ""],
  );
  assert.equal(
    run(process.execPath, [SCRIPT, "--otra"], { cwd: root }).status,
    2,
  );
});

test("la orden cumple en el repositorio real, sin escribir en él", () => {
  const real = run(process.execPath, [SCRIPT], { cwd: REPOSITORY });
  assert.equal(real.stderr, "");
  assert.match(
    real.stdout,
    /^Idiomas de iOS: 7 idiomas y [1-9]\d* claves, iguales que en Android\n$/,
  );
  assert.equal(real.status, 0);
});
