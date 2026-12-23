import { Fragment, type ReactNode } from "react";

/** Un hueco `{nombre}` recibe un nodo; una marca `<nombre>…</nombre>`, una función. */
export type RichSlot = ReactNode | ((text: string) => ReactNode);

const TOKEN = /<(\w+)>(.*?)<\/\1>|\{(\w+)\}/g;

function fill(slot: RichSlot, inner: string, whole: string): ReactNode {
  if (typeof slot === "function") return slot(inner);
  return slot === undefined ? whole : slot;
}

/**
 * Texto del catálogo con huecos para nodos: así una frase con negrita, código
 * o datos sigue siendo una sola entrada que cada idioma ordena a su manera.
 * El texto siempre viene del catálogo; los datos entran solo por los huecos.
 */
export function Rich({
  text,
  slots,
}: {
  text: string;
  slots: Record<string, RichSlot>;
}) {
  const parts: ReactNode[] = [];
  let last = 0;
  for (const match of text.matchAll(TOKEN)) {
    const [whole, tag, inner = "", name] = match;
    parts.push(text.slice(last, match.index));
    parts.push(fill(slots[tag ?? name ?? ""], inner, whole));
    last = match.index + whole.length;
  }
  parts.push(text.slice(last));
  return (
    <>
      {parts.map((part, index) => (
        <Fragment key={index}>{part}</Fragment>
      ))}
    </>
  );
}
