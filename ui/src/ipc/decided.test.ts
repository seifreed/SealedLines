// La proyección decide (docs/decisions/0019, 0021 y 0026): las reglas, las
// cifras y los hechos del núcleo llegan resueltos en `View` y la interfaz no
// los repite. Lo que un tipo puede impedir lo impide el tipo, y aquí se
// comprueba que lo hace. Para el resto, las reglas `no-restricted-syntax` de
// `lint/decided.js` avisan al escribir y esta prueba repasa las fuentes: es
// una red contra descuidos, no una demostración.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { LOCALES } from "../i18n/locales";
import type { ScreenOf, View, Wire, WireView } from "./types";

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
    "una decisión por la clave de un mensaje del núcleo",
    /\.key\b/,
    // Quien redacta el mensaje y quien reconoce un rechazo del adaptador.
    ["screens/coreText.ts", "ipc/dispatch.ts"],
  ],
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
  [
    "una cifra fija que puede ser un hecho del núcleo",
    /^(export )?const [A-Z][A-Z0-9_]* = -?\d[\d_.]*;/m,
    // Cifras de la propia interfaz, cada una con su motivo junto a ella:
    // ritmos de sondeo, captura y animación, límite de avisos, escala de la
    // vista, margen del código y conversión de bytes. Ninguna pantalla.
    [
      "state/useController.ts",
      "state/usePrivacy.ts",
      "state/useZoom.ts",
      "ipc/report.ts",
      "i18n/number.ts",
      "lib/qr.ts",
      "lib/figures.ts",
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
    `view.error?.key === "import_header"`,
    `<input maxLength={64} />`,
    `rows.length >= 100`,
    `const INVISIBLE = /[\\u200b-\\u200f]/g;`,
    `{ kind: "private", position: line.position }`,
    `const HEADER_FIELDS_SHARED = 0;`,
  ];
  expect(
    FORBIDDEN.map(([, pattern], index) => pattern.test(samples[index] ?? "")),
  ).toEqual(samples.map(() => true));
  // Y el límite numérico también como `min`, `max` y `step`.
  for (const sample of [`min="1"`, `max={250}`, `step={2}`])
    expect(FORBIDDEN[2]?.[1].test(sample)).toBe(true);
  expect(FORBIDDEN[2]?.[1].test(`min={bounds.first}`)).toBe(false);
});

it("la proyección decide: lo que la interfaz no debe leer no tiene tipo que leer", () => {
  // El código de diagnóstico y el número de etapa viajan, pero para la
  // interfaz no son ni texto ni número: compararlos o pintarlos no compila.
  expectTypeOf<NonNullable<View["error_code"]>>().not.toBeString();
  expectTypeOf<ScreenOf<"demo">["stage"]>().not.toBeNumber();
  expectTypeOf<View["error_code"]>().not.toEqualTypeOf<
    WireView["error_code"]
  >();
  // En el cable siguen siendo lo que eran: el contrato no cambia.
  expectTypeOf<WireView["error_code"]>().toEqualTypeOf<string | null>();
  expectTypeOf<ScreenOf<"demo", Wire>["stage"]>().toEqualTypeOf<0 | 1 | 2>();
  // Y lo que dice el núcleo no es nunca un texto que buscar o comparar.
  expectTypeOf<NonNullable<View["notice"]>>().not.toBeString();
  expectTypeOf<NonNullable<View["error"]>>().not.toBeString();
});
