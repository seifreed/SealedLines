import { useFormat, useMessages } from "../i18n/I18nProvider";
import type { Segment } from "../ipc/types";

/** Escribe el código de un carácter señalado, como `[U+202E]`. */
function useCodeMark(): (code: string) => string {
  const t = useMessages().review;
  const format = useFormat();
  return (code) => format.text(t.invisibleCode, { code });
}

/**
 * Texto ya partido por el núcleo como una sola cadena, para los sitios que
 * componen una frase con él. El carácter señalado no existe en la interfaz:
 * solo llega su código.
 */
export function useShownText(): (segments: readonly Segment[]) => string {
  const mark = useCodeMark();
  return (segments) =>
    segments
      .map((segment) => ("code" in segment ? mark(segment.code) : segment.text))
      .join("");
}

/**
 * Texto de un mensaje ya partido por el núcleo. Cada carácter de la lista
 * cerrada de `contracts/shown-text.json` (controles, separadores de línea,
 * controles de dirección y lo que Unicode manda no pintar, incluidas las
 * etiquetas) llega como su código y se pinta aislado de la dirección del texto
 * que lo rodea; seleccionarlo o copiarlo da el código. No es «todo lo que no
 * se ve»: los espacios y los selectores de presentación U+FE0E y U+FE0F llegan
 * dentro del texto (decisión 0038).
 */
export function Segments({ segments }: { segments: readonly Segment[] }) {
  const mark = useCodeMark();
  // Los trozos no cambian de orden ni se editan: su lugar los identifica.
  return segments.map((segment, place) =>
    "code" in segment ? (
      <bdi key={place} className="marked-code" dir="ltr">
        {mark(segment.code)}
      </bdi>
    ) : (
      <span key={place}>{segment.text}</span>
    ),
  );
}
