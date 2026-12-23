// La proyección decide (docs/decisions/0019-la-proyeccion-decide.md): las
// reglas del núcleo llegan resueltas en `View` y la interfaz no las repite.
// La regla `no-restricted-syntax` de `lint/eslint.config.js` lo impide al
// escribir; esta prueba lo comprueba sobre las fuentes, sin depender de ella.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { LOCALES } from "../i18n/locales";

const root = join(import.meta.dirname, "..");
/** Catálogo de un idioma: `i18n/es.ts`, `i18n/gl/case.ts`… */
const CATALOG = new RegExp(`^i18n/(${LOCALES.join("|")})[./]`);
/** Fuentes de la interfaz: sin pruebas, sin su soporte y sin los catálogos. */
const sources = readdirSync(root, { recursive: true, encoding: "utf8" })
  .map((name) => name.replaceAll("\\", "/"))
  .filter(
    (name) =>
      /\.tsx?$/.test(name) &&
      !/\.test\.tsx?$/.test(name) &&
      !name.startsWith("test/") &&
      !CATALOG.test(name),
  );

/** Formas que tenían las reglas retiradas, y dónde se admite cada una. */
const FORBIDDEN: [string, RegExp, string[]][] = [
  [
    "un estado del núcleo escrito como valor",
    /["'`](pendiente|cotejado|discrepancia|satisfecha|cancelada)["'`]/,
    // Aquí solo se declaran como tipo.
    ["ipc/types.ts"],
  ],
  [
    "una búsqueda de texto en un mensaje",
    /\.(includes|startsWith|endsWith|indexOf|search|match)\(\s*["'`]/,
    [],
  ],
  ["un código de fallo del núcleo", /["'`][A-Z]+_[A-Z_]+["'`]/, []],
  ["una decisión por el código del fallo", /\.error_code\b/, []],
  [
    "un límite del núcleo escrito a mano",
    /\b(minLength|maxLength)=(\{\s*\d|["']\d)/,
    [],
  ],
  ["un tamaño de página escrito a mano", /\.length\s*[<>]=?\s*\d{2,}/, []],
];

it("la proyección decide: no queda un módulo de reglas del núcleo en la interfaz", () => {
  expect(sources.length).toBeGreaterThan(40);
  expect(existsSync(join(root, "lib/rules.ts"))).toBe(false);
  expect(sources.filter((name) => /rules/i.test(name))).toEqual([]);
});

it.each(FORBIDDEN)(
  "la proyección decide: ninguna fuente contiene %s",
  (_, pattern, allowed) => {
    const offenders = sources.filter(
      (name) =>
        !allowed.includes(name) &&
        pattern.test(readFileSync(join(root, name), "utf8")),
    );
    expect(offenders).toEqual([]);
  },
);

it("la proyección decide: la comprobación reconoce las formas que busca", () => {
  const samples = [
    `c.comparison === "discrepancia"`,
    `warning.includes("invisibles")`,
    `code === "IMP_HEADER"`,
    `view.error_code === null`,
    `<input maxLength={64} />`,
    `rows.length >= 100`,
  ];
  expect(
    FORBIDDEN.map(([, pattern], index) => pattern.test(samples[index] ?? "")),
  ).toEqual(samples.map(() => true));
});
