// La forma de un catálogo: la de `es`, sin atarla a sus textos concretos. Cada
// idioma tipa sus áreas con ella, y así no compila si le falta o le sobra una
// entrada.
import type { es } from "./es";

type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : { readonly [K in keyof T]: Widen<T[K]> };

export type Messages = Widen<typeof es>;
