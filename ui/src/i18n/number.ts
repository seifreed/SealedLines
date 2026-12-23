/** Bytes de un megabyte, tal como los cuenta el núcleo en sus límites. */
const BYTES_PER_MEGABYTE = 1024 * 1024;

/**
 * Cifras de un idioma para los textos: enteros con los millares separados por
 * `group` y tamaños en megabytes, con un decimal como mucho.
 */
export function numbersFor(locale: string, group: string) {
  const integers = new Intl.NumberFormat(locale, {
    maximumFractionDigits: 0,
    useGrouping: "always",
  });
  const decimals = new Intl.NumberFormat(locale, {
    maximumFractionDigits: 1,
    useGrouping: false,
  });
  return {
    /** «50 000»: el separador de millares es el que pide el catálogo. */
    integer: (value: number): string =>
      integers
        .formatToParts(value)
        .map((part) => (part.type === "group" ? group : part.value))
        .join(""),
    /** «10»: megabytes de un tamaño en bytes. */
    megabytes: (bytes: number): string =>
      decimals.format(bytes / BYTES_PER_MEGABYTE),
  };
}
