/** Posición de un mensaje con dos cifras: 3 se pinta como «03». */
export const pos = (position: number): string =>
  String(position).padStart(2, "0");

/**
 * Los primeros `max` caracteres de `text`, contados como los cuenta el
 * núcleo: uno por punto de código. `maxLength` cuenta unidades UTF-16 y da
 * por dos cada emoji y cada carácter fuera del plano básico.
 */
export const clip = (text: string, max: number): string =>
  Array.from(text).slice(0, max).join("");
