// Lo que dice el núcleo llega como clave con datos y aquí se escribe en el
// idioma activo, en el momento de pintar: cambiar de idioma cambia también
// los avisos que ya estaban en pantalla. La interfaz no decide nada con
// ellos. Aquí se encuentran las claves de `ipc/text.ts` y el catálogo, y aquí
// se comprueba que casan. Motivo: docs/decisions/0026-mensajes-por-clave.md.
import { useMemo } from "react";
import { es } from "../i18n/es";
import { fill, type Format } from "../i18n/format";
import { useFormat, useMessages } from "../i18n/I18nProvider";
import type { Holes, Messages } from "../i18n/messages";
import type { ImportWarning, Notice, Refusal, Rejection } from "../ipc/text";
import { pos } from "../lib/format";

/** Mensaje del núcleo: una clave y, si los tiene, sus datos. */
interface Keyed {
  key: string;
  args?: Readonly<Record<string, number>>;
}

/** Nombres de los datos de la clave `K` de los mensajes `M`. */
type ArgsOf<M extends Keyed, K> = M extends { key: infer Keys; args: infer A }
  ? K extends Keys
    ? keyof A
    : never
  : never;

/**
 * Los textos `T` tal cual, si son los de las claves `M`: uno por clave (la
 * restricción no admite que falte), ninguno de una clave que no exista y
 * cada uno con exactamente los huecos de los datos que el núcleo envía con
 * ella. El texto que no cumple se queda sin valor posible.
 */
type Agreed<M extends Keyed, T extends Record<M["key"], string>> = {
  readonly [K in keyof T]: K extends M["key"]
    ? [Holes<T[K]>, ArgsOf<M, K>] extends [ArgsOf<M, K>, Holes<T[K]>]
      ? T[K]
      : never
    : never;
};

type Reference = typeof es.core;

/**
 * El catálogo de referencia, tal como lo acepta el compilador: no compila si
 * a `es` le falta el texto de una clave, le sobra el de una que el núcleo ya
 * no envía, o un texto nombra un dato que su clave no lleva o calla uno que
 * lleva. Que los demás idiomas tengan las mismas entradas lo exige su tipo
 * (`Catalog`), y los mismos huecos, la prueba de paridad.
 */
export const REFERENCE: {
  notices: Agreed<Notice, Reference["notices"]>;
  refusals: Agreed<Refusal, Reference["refusals"]>;
  rejections: Agreed<Rejection, Reference["rejections"]>;
  warnings: Agreed<{ key: ImportWarning }, Reference["warnings"]>;
} = es.core;

/** Nombre de cada dato que el núcleo envía con alguna clave. */
type ArgName = ArgsOf<Notice, Notice["key"]> | ArgsOf<Refusal, Refusal["key"]>;

/**
 * Cómo se escribe cada dato. Un dato nuevo en `ipc/text.ts` no compila hasta
 * tener aquí su forma: una posición del recibo, con dos cifras, o una
 * cantidad, con los millares del idioma.
 */
const WRITTEN_AS = new Map(
  Object.entries({
    position: "position",
    min_chars: "amount",
    max_bytes: "amount",
    max_mebibytes: "amount",
    max_records: "amount",
    max_messages: "amount",
    max_participants: "amount",
  } satisfies Record<ArgName, "position" | "amount">),
);

/** Lo que dice el núcleo, escrito en un idioma. */
export interface CoreText {
  notice: (notice: Notice) => string;
  refusal: (refusal: Refusal) => string;
  rejection: (rejection: Rejection) => string;
  warning: (warning: ImportWarning) => string;
  /** Nombre de un expediente sin etiqueta, por el principio de su recibo. */
  receipt: (shortId: string) => string;
}

/** Redactor de lo que dice el núcleo en el idioma de `messages`. */
export function coreTextFor(messages: Messages, format: Format): CoreText {
  const { notices, refusals, rejections, warnings, labels } = messages.core;
  const written = (message: Notice | Refusal): Record<string, string> =>
    "args" in message
      ? Object.fromEntries(
          Object.entries(message.args).map(([name, value]) => [
            name,
            WRITTEN_AS.get(name) === "position"
              ? pos(value)
              : format.integer(value),
          ]),
        )
      : {};
  return {
    notice: (notice) => fill(notices[notice.key], written(notice)),
    refusal: (refusal) => fill(refusals[refusal.key], written(refusal)),
    rejection: (rejection) => rejections[rejection.key],
    warning: (warning) => warnings[warning],
    receipt: (shortId) => format.text(labels.receipt, { short_id: shortId }),
  };
}

/** Redactor de lo que dice el núcleo, en el idioma activo. */
export function useCoreText(): CoreText {
  const messages = useMessages();
  const format = useFormat();
  return useMemo(() => coreTextFor(messages, format), [messages, format]);
}
