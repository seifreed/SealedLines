// La forma de un catálogo es la de `es`. Hay dos vistas de ella:
// `Catalog`, lo que escribe cada idioma (solo textos y formas plurales), y
// `Messages`, lo que usa la interfaz, donde cada texto recuerda los huecos
// `{nombre}` que tiene en `es`: rellenarlo sin un dato no compila.
import type { es } from "./es";
import type { PluralForms } from "./plural";

declare const HOLES: unique symbol;

/** Nombres de los huecos `{nombre}` de un texto. */
type Holes<S> = S extends `${string}{${infer Name}}${infer Rest}`
  ? Name | Holes<Rest>
  : never;

/** Texto con los huecos `H`, que `Format.text` rellena. */
export type Template<H extends string> = string & { readonly [HOLES]: H };

/** Formas plurales de un texto con los huecos `H`, para `Format.plural`. */
export type Plural<H extends string> = PluralForms & { readonly [HOLES]: H };

/** Formas plurales escritas en `es`: llevan siempre `other`. */
interface Forms {
  readonly other: string;
}

type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : T extends Forms
      ? PluralForms
      : { readonly [K in keyof T]: Widen<T[K]> };

type Typed<T> = T extends string
  ? [Holes<T>] extends [never]
    ? string
    : Template<Holes<T>>
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : T extends Forms
      ? Plural<Holes<T[keyof T]>>
      : { readonly [K in keyof T]: Typed<T[K]> };

/** Lo que escribe un idioma: no compila si le falta o le sobra una entrada. */
export type Catalog = Widen<typeof es>;

/** Lo que lee la interfaz: los textos del idioma activo, con sus huecos. */
export type Messages = Typed<typeof es>;
