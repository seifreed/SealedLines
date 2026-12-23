// Paridad de los siete catálogos con el de referencia: mismas entradas, ningún
// texto vacío, ninguno copiado del castellano sin motivo y los mismos huecos.
import { SAMPLES, dataOf } from "../test/catalogSamples";
import { SAME_AS_SPANISH } from "../test/sameAsSpanish";
import { CATALOGS, LOCALES, entryPaths, type Locale } from "./catalog";
import { es } from "./es";

type Leaf = string | ((...args: never[]) => string);

/** Entradas de un catálogo por su ruta, sin la clase de valor. */
function leaves(node: unknown, prefix = ""): [string, Leaf][] {
  if (typeof node === "string" || typeof node === "function")
    return [[prefix, node as Leaf]];
  return Object.entries(node as object).flatMap(([key, value]) =>
    leaves(value, prefix ? `${prefix}.${key}` : key),
  );
}

/** Huecos `{nombre}` y marcas `<nombre>` de un texto, ordenados. */
const tokens = (text: string) =>
  [...text.matchAll(/\{\w+\}|<\/?\w+>/g)].map(([token]) => token).sort();

/** Textos que da una entrada: el suyo, o el de cada llamada de muestra. */
function renderings(path: string, leaf: Leaf): string[] {
  if (typeof leaf === "string") return [leaf];
  const call = leaf as (...args: readonly unknown[]) => string;
  return (SAMPLES[path] ?? []).map((args) => call(...args));
}

const reference = new Map(leaves(es));
const translated = LOCALES.filter((locale) => locale !== "es");

it("paridad: los siete idiomas tienen catálogo y cada función, llamadas de muestra", () => {
  expect(Object.keys(CATALOGS)).toEqual([...LOCALES]);
  const functions = [...reference]
    .filter(([, leaf]) => typeof leaf === "function")
    .map(([path]) => path);
  expect(Object.keys(SAMPLES).sort()).toEqual(functions.sort());
});

it.each(LOCALES)(
  "paridad: «%s» tiene exactamente las entradas de «es»",
  (locale) => {
    expect(entryPaths(CATALOGS[locale]).sort()).toEqual(entryPaths(es).sort());
  },
);

it.each(LOCALES)("paridad: «%s» no tiene ningún texto vacío", (locale) => {
  for (const [path, leaf] of leaves(CATALOGS[locale]))
    for (const text of renderings(path, leaf))
      expect(text.trim(), path).not.toBe("");
});

it.each(LOCALES)(
  "paridad: «%s» conserva los huecos, las marcas y los datos de cada entrada",
  (locale) => {
    for (const [path, leaf] of leaves(CATALOGS[locale])) {
      const original = reference.get(path);
      if (original === undefined) throw new Error(path);
      const expected = renderings(path, original);
      renderings(path, leaf).forEach((text, index) => {
        const source = expected[index] ?? "";
        expect(tokens(text), path).toEqual(tokens(source));
        // Un dato que el castellano enseña, el otro idioma también.
        for (const datum of dataOf(SAMPLES[path]?.[index] ?? []))
          if (source.includes(datum)) expect(text, path).toContain(datum);
      });
    }
  },
);

/** Rutas cuyo texto es idéntico al castellano en todas sus muestras. */
function sameAsSpanish(locale: Locale): string[] {
  return leaves(CATALOGS[locale])
    .filter(([path, leaf]) => {
      const original = reference.get(path);
      return (
        original !== undefined &&
        renderings(path, leaf).join("\n") ===
          renderings(path, original).join("\n")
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
  expect(CATALOGS.es.exposure.percent("66,67")).toBe("66,67 %");
  expect(CATALOGS.en.exposure.percent("66,67")).toBe("66.67%");
});
