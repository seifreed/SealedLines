/** Enumeración de un idioma: «02», «02 y 03», «02, 03 y 04». */
export function listFor(locale: string) {
  const format = new Intl.ListFormat(locale, {
    style: "long",
    type: "conjunction",
  });
  return (items: readonly string[]): string => format.format(items);
}
