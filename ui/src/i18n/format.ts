// Composición de los textos del catálogo. Los catálogos solo aportan datos:
// textos con huecos `{nombre}` y formas plurales. Aquí está la única lógica
// que los rellena, elige la forma de una cantidad, enumera y escribe cifras
// como pide el idioma activo. Un hueco solo admite texto: quien trae un
// número decide cómo se escribe. Una cantidad pasa por `integer` («50 000
// registros»); un número que identifica (un registro, una línea, una
// posición) se escribe sin separar, con `String` o `pos`. La cantidad de un
// plural, `{count}`, la escribe `plural` con `integer`.
import { listFor } from "./list";
import type { Locale } from "./locales";
import type { Plural, Template } from "./messages";
import { numbersFor } from "./number";
import { pluralFor } from "./plural";

/** Dato que rellena un hueco: texto ya escrito, nunca un número suelto. */
export type Value = string;

const HOLE = /\{(\w+)\}/g;

/** Rellena los huecos de un texto; uno sin dato se deja como está. */
export function fill(
  template: string,
  values: Readonly<Record<string, Value>>,
): string {
  return template.replace(HOLE, (hole, name: string) => values[name] ?? hole);
}

/** Lo que un idioma hace con los datos del catálogo. */
export interface Format {
  /** Texto con cada hueco relleno. */
  text: <H extends string>(
    template: Template<H>,
    values: Readonly<Record<H, Value>>,
  ) => string;
  /**
   * Forma que pide la gramática para `count`, con los huecos rellenos. El
   * hueco `{count}` es la propia cantidad, escrita como `integer`.
   */
  plural: <H extends string>(
    forms: Plural<H>,
    count: number,
    ...values: [Exclude<H, "count">] extends [never]
      ? []
      : [Readonly<Record<Exclude<H, "count">, Value>>]
  ) => string;
  /**
   * Forma que pide la gramática para `count`, sin rellenar: para quien pone
   * nodos, y no textos, en sus huecos.
   */
  form: <H extends string>(forms: Plural<H>, count: number) => Template<H>;
  /** Enumeración: «02», «02 y 03», «02, 03 y 04». */
  list: (items: readonly string[]) => string;
  /** Entero con los millares separados: «50 000». */
  integer: (value: number) => string;
  /** Mebibytes (MiB) de un tamaño en bytes: «10». */
  mebibytes: (bytes: number) => string;
  /** Centésimas como decimal con dos cifras: 6667 es «66,67». */
  hundredths: (value: number) => string;
}

/** Composición de textos en un idioma. */
export function formatFor(locale: Locale): Format {
  const choose = pluralFor(locale);
  const numbers = numbersFor(locale);
  // La forma elegida tiene los huecos del conjunto: lo exige la paridad.
  const form = <H extends string>(forms: Plural<H>, count: number) =>
    choose(count, forms) as Template<H>;
  return {
    text: (template, values) => fill(template, values),
    plural: (forms, count, ...[values]) =>
      fill(form(forms, count), { ...values, count: numbers.integer(count) }),
    form,
    list: listFor(locale),
    ...numbers,
  };
}
