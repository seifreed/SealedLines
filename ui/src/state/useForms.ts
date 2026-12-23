import { useCallback, useState } from "react";
import type { Action, Screen, View } from "../ipc/types";

/**
 * Lo que la persona ha escrito o marcado en cada pantalla y aún no ha enviado.
 * Vive por encima de las pantallas porque debe sobrevivir a la cubierta de
 * privacidad, que las retira del DOM, y se vacía con las reglas de abajo.
 */
export interface Forms {
  unlock: { phrase: string; confirmation: string };
  /** `start` y `end` son nulos hasta que la persona escribe el tramo. */
  import: { query: string; start: number | null; end: number | null };
  range: { checks: RangeChecks };
  draft: { label: string; slots: readonly number[] };
  case: { comparison: string };
  preview: { all: boolean };
}
/** Las tres confirmaciones que el núcleo exige para aceptar un tramo. */
export type RangeChecks = Pick<
  Extract<Action, { type: "accept_range" }>,
  "boundaries" | "participants" | "warnings"
>;
export type FormName = keyof Forms;
type Update<K extends FormName> =
  Partial<Forms[K]> | ((current: Forms[K]) => Partial<Forms[K]>);
/** El formulario de una pantalla: su valor y cómo cambiarlo. */
export interface Form<K extends FormName> {
  value: Forms[K];
  set: (update: Update<K>) => void;
}

export const EMPTY_FORMS: Forms = {
  unlock: { phrase: "", confirmation: "" },
  import: { query: "", start: null, end: null },
  range: {
    checks: { boundaries: false, participants: false, warnings: false },
  },
  draft: { label: "", slots: [] },
  case: { comparison: "" },
  preview: { all: false },
};

/**
 * Al cambiar de pantalla se descartan las selecciones y confirmaciones; la
 * búsqueda solo se conserva dentro de la importación. La etiqueta, el tramo y
 * el identificador escrito se mantienen hasta el bloqueo.
 */
export function afterScreenChange(forms: Forms, next: Screen["type"]): Forms {
  return {
    ...forms,
    import: next === "import" ? forms.import : { ...forms.import, query: "" },
    range: EMPTY_FORMS.range,
    draft: { ...forms.draft, slots: [] },
    preview: EMPTY_FORMS.preview,
  };
}

/** Con el almacén bloqueado no queda ningún texto escrito; el tramo sí. */
export function afterLock(forms: Forms): Forms {
  return {
    ...forms,
    unlock: EMPTY_FORMS.unlock,
    import: { ...forms.import, query: "" },
    draft: { ...forms.draft, label: "" },
    case: EMPTY_FORMS.case,
  };
}

interface Seen {
  screen: Screen["type"];
  locked: boolean;
  mode: View["mode"];
}

/** Aplica las reglas de vaciado que correspondan al paso de `seen` a `view`. */
export function settle(forms: Forms, seen: Seen, view: View): Forms {
  const changed = seen.screen !== view.screen.type;
  const relocked =
    view.locked && (seen.locked !== view.locked || seen.mode !== view.mode);
  const moved = changed ? afterScreenChange(forms, view.screen.type) : forms;
  return relocked ? afterLock(moved) : moved;
}

function patch<K extends FormName>(
  forms: Forms,
  name: K,
  update: Update<K>,
): Forms {
  const current = forms[name];
  const changes = typeof update === "function" ? update(current) : update;
  return { ...forms, [name]: { ...current, ...changes } };
}

export type FormSet = { [K in FormName]: Form<K> };

/** Formularios de todas las pantallas, vaciados según la proyección vigente. */
export function useForms(view: View): FormSet {
  const [forms, setForms] = useState(EMPTY_FORMS);
  const [seen, setSeen] = useState<Seen>({
    screen: view.screen.type,
    locked: view.locked,
    mode: view.mode,
  });
  // Durante el propio render: en un efecto, el vaciado podía llegar después de
  // una pulsación ya hecha sobre la pantalla nueva.
  if (
    seen.screen !== view.screen.type ||
    seen.locked !== view.locked ||
    seen.mode !== view.mode
  ) {
    setSeen({
      screen: view.screen.type,
      locked: view.locked,
      mode: view.mode,
    });
    setForms(settle(forms, seen, view));
  }
  const change = useCallback(
    <K extends FormName>(name: K, update: Update<K>) => {
      setForms((current) => patch(current, name, update));
    },
    [],
  );
  const form = <K extends FormName>(name: K): Form<K> => ({
    value: forms[name],
    set: (update) => {
      change(name, update);
    },
  });
  return {
    unlock: form("unlock"),
    import: form("import"),
    range: form("range"),
    draft: form("draft"),
    case: form("case"),
    preview: form("preview"),
  };
}
