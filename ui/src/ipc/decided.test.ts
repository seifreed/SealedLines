// La proyección decide (docs/decisions/0019-la-proyeccion-decide.md y 0021):
// las reglas, las cifras y los hechos del núcleo llegan resueltos en `View` y
// la interfaz no los repite. Las reglas `no-restricted-syntax` de
// `lint/decided.js` lo impiden al escribir; esta prueba lo comprueba sobre las
// fuentes, sin depender de ellas.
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
    /\b(minLength|maxLength|min|max|step)=(\{\s*\d|["']\d)/,
    [],
  ],
  ["un tamaño de página escrito a mano", /\.length\s*[<>]=?\s*\d{2,}/, []],
  [
    "una definición propia de carácter invisible",
    /\\u(200[b-f]|202[a-e]|206\d|feff)|[\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]|codePointAt/i,
    [],
  ],
  [
    "una línea fabricada por la interfaz",
    /\bkind:\s*["'`](private|revealed)["'`]\s*,/,
    [],
  ],
  ["una decisión por el número de la etapa del ejemplo", /\.stage\b/, []],
  [
    "una cifra fija que puede ser un hecho del núcleo",
    /^(export )?const [A-Z][A-Z0-9_]* = -?\d[\d_.]*;/m,
    // Cifras de la propia interfaz, cada una con su motivo junto a ella:
    // ritmos de sondeo, captura y animación, límite de avisos, escala de la
    // vista, margen del código y conversión de bytes.
    [
      "state/useController.ts",
      "state/usePrivacy.ts",
      "state/useZoom.ts",
      "ipc/report.ts",
      "i18n/number.ts",
      "lib/qr.ts",
      "screens/scan/ScanScreen.tsx",
      "screens/scan/luma.ts",
      "screens/codes/CodesScreen.tsx",
    ],
  ],
];

/** Textos de los siete catálogos, sin comentarios. */
const catalog = LOCALES.flatMap((locale) =>
  readdirSync(join(root, "i18n", locale), { encoding: "utf8" })
    .filter((name) => name.endsWith(".ts"))
    .map((name): [string, string] => [
      `${locale}/${name}`,
      readFileSync(join(root, "i18n", locale, name), "utf8").replace(
        /\/\*[\s\S]*?\*\/|\/\/.*$/gm,
        "",
      ),
    ]),
);

it("la proyección decide: el catálogo no escribe ninguna cifra, las interpola", () => {
  expect(catalog.length).toBeGreaterThan(4 * LOCALES.length);
  const figure = /\d{2,}/;
  expect(catalog.filter(([, text]) => figure.test(text))).toEqual([]);
  // La comprobación reconoce lo que busca.
  expect(figure.test("El archivo ocupa más de 10 MB")).toBe(true);
  expect(figure.test("más de 50 000 mensajes")).toBe(true);
  expect(figure.test("Compartir solo el 02")).toBe(true);
});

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
    `const INVISIBLE = /[\\u200b-\\u200f]/g;`,
    `{ kind: "private", position: line.position }`,
    `screen.stage === STAGE.requested`,
    `const HEADER_FIELDS_SHARED = 0;`,
  ];
  expect(
    FORBIDDEN.map(([, pattern], index) => pattern.test(samples[index] ?? "")),
  ).toEqual(samples.map(() => true));
  // Y el límite numérico también como `min`, `max` y `step`.
  for (const sample of [`min="1"`, `max={250}`, `step={2}`])
    expect(FORBIDDEN[4]?.[1].test(sample)).toBe(true);
  expect(FORBIDDEN[4]?.[1].test(`min={bounds.first}`)).toBe(false);
});
