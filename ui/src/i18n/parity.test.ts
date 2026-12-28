// Paridad de los siete catálogos con el de referencia: mismas entradas, ningún
// texto vacío, ninguno copiado del castellano sin motivo y los mismos huecos.
import { SAME_AS_SPANISH } from "../test/sameAsSpanish";
import { CATALOGS, LOCALES, messagesFor, type Locale } from "./catalog";
import {
  catalogEntries,
  entryPaths,
  type CatalogLeaf,
} from "../test/catalogPaths";
import { es } from "./es";
import { formatFor } from "./format";
/** Textos de una entrada: el suyo, o el de cada forma plural. */
const textsOf = (leaf: CatalogLeaf): string[] =>
  typeof leaf === "string" ? [leaf] : Object.values(leaf);

const TOKEN = /\{\w+\}|<\/?\w+>/g;

/**
 * Huecos `{nombre}` y marcas `<nombre>` de una entrada, ordenados. De un
 * texto, todos; de unas formas plurales, los que usa alguna: una forma puede
 * no nombrar la cantidad («Es un único código»).
 */
function tokens(leaf: CatalogLeaf): string[] {
  const found = textsOf(leaf).flatMap((text) =>
    [...text.matchAll(TOKEN)].map(([token]) => token),
  );
  return (typeof leaf === "string" ? found : [...new Set(found)]).sort();
}

const reference = new Map(catalogEntries(es));
const translated = LOCALES.filter((locale) => locale !== "es");

it("paridad: los siete idiomas tienen catálogo y ninguno lleva lógica", () => {
  expect(Object.keys(CATALOGS)).toEqual([...LOCALES]);
  expect(() => catalogEntries({ entry: () => "texto" })).toThrow("entry");
});

it.each(LOCALES)(
  "paridad: «%s» tiene exactamente las entradas de «es»",
  (locale) => {
    expect(entryPaths(CATALOGS[locale]).sort()).toEqual(entryPaths(es).sort());
  },
);

it.each(LOCALES)("paridad: «%s» no tiene ningún texto vacío", (locale) => {
  for (const [path, leaf] of catalogEntries(CATALOGS[locale]))
    for (const text of textsOf(leaf)) expect(text.trim(), path).not.toBe("");
});

it.each(LOCALES)(
  "paridad: «%s» conserva los huecos y las marcas de cada entrada",
  (locale) => {
    // Con los mismos huecos, cada dato que enseña el castellano llega también
    // al otro idioma: los rellena la misma llamada.
    for (const [path, leaf] of catalogEntries(CATALOGS[locale])) {
      const original = reference.get(path);
      if (original === undefined) throw new Error(path);
      expect(tokens(leaf), path).toEqual(tokens(original));
    }
  },
);

it("paridad: una forma plural con un hueco que `es` no tiene se detecta", () => {
  expect(tokens({ one: "{a}", other: "{a} {count}" })).toEqual([
    "{a}",
    "{count}",
  ]);
  expect(tokens({ other: "{a} {b}" })).not.toEqual(
    tokens({ one: "{a}", other: "{a}" }),
  );
});

/** Rutas cuyo texto es idéntico al castellano en todas sus muestras. */
function sameAsSpanish(locale: Locale): string[] {
  return catalogEntries(CATALOGS[locale])
    .filter(([path, leaf]) => {
      const original = reference.get(path);
      return (
        original !== undefined &&
        textsOf(leaf).join("\n") === textsOf(original).join("\n")
      );
    })
    .map(([path]) => path)
    .sort();
}

it.each(translated)(
  "paridad: «%s» solo coincide con el castellano donde está justificado",
  (locale) => {
    // La lista es exacta: tampoco admite una justificación que ya no haga falta.
    expect(sameAsSpanish(locale)).toEqual([...SAME_AS_SPANISH[locale]].sort());
  },
);

it("paridad: las listas de coincidencias son una parte pequeña de cada catálogo", () => {
  for (const locale of translated)
    expect(SAME_AS_SPANISH[locale].length).toBeLessThan(reference.size / 4);
});

it("el porcentaje lleva el signo decimal del idioma", () => {
  const percent = (locale: Locale) => {
    const format = formatFor(locale);
    return format.text(messagesFor(locale).exposure.percent, {
      value: format.hundredths(6667),
    });
  };
  expect(percent("es")).toBe("66,67 %");
  expect(percent("en")).toBe("66.67%");
  expect(percent("oc-aranes")).toBe("66,67 %");
});

it("ejemplo: la pregunta cita una palabra que el mensaje compartido contiene", () => {
  // En euskera la cita va declinada («horrek»); el mensaje dice «hori».
  const declined: Partial<Record<Locale, string>> = { eu: "hori" };
  for (const locale of LOCALES) {
    const { conversation, stages } = CATALOGS[locale].demo;
    const [, quoted] = /[«“](.+)[»”]/.exec(stages.delivered) ?? [];
    if (!quoted) throw new Error(`${locale}: la pregunta no cita nada`);
    const word = declined[locale] ?? quoted;
    expect(
      conversation.third.toLowerCase().split(/[^\p{L}]+/u),
      locale,
    ).toContain(word);
  }
});
