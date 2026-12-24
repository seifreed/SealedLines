import type { Messages } from "../i18n/catalog";
import type { Action } from "../ipc/types";

/**
 * La acción que abre el ejemplo ficticio con su conversación en el idioma
 * activo: el núcleo pone el guion y no escribe ningún texto.
 */
export function openDemo(t: Messages["demo"]["conversation"]): Action {
  return {
    type: "demo",
    label: t.label,
    other_label: t.otherLabel,
    texts: [t.first, t.second, t.third],
  };
}
