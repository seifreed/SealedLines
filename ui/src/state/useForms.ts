import { useCallback, useState } from "react";
import type { Action, Screen, ScreenOf, View } from "../ipc/types";

/**
 * Lo que la persona ha escrito o marcado y aún no ha enviado. Vive por encima
 * de las pantallas porque debe sobrevivir a la cubierta de privacidad, que las
 * retira del DOM. Cada formulario trata de algo concreto (su sujeto: un
 * expediente, un archivo en revisión, una vista de consentimiento) y se vacía
 * en cuanto la proyección deja de tratar de eso mismo: nada de lo escrito
 * para una cosa aparece en otra. Motivo: docs/decisions/0030.
 */
export interface Forms {
  unlock: { phrase: string; confirmation: string };
  /** Lo tecleado en la búsqueda; nulo si no se ha tocado desde la vigente. */
  search: { query: string | null };
  /**
   * Lo tecleado en cada extremo del tramo, tal cual: un campo vaciado es
   * `""`. Nulo mientras la persona no lo toca.
   */
  span: { start: string | null; end: string | null };
  range: { checks: RangeChecks };
  recipient: { label: string };
  draft: { slots: readonly number[] };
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
/** Un formulario: su valor y cómo cambiarlo. */
export interface Form<K extends FormName> {
  value: Forms[K];
  set: (update: Update<K>) => void;
}

export const EMPTY_FORMS: Forms = {
  unlock: { phrase: "", confirmation: "" },
  search: { query: null },
  span: { start: null, end: null },
  range: {
    checks: { boundaries: false, participants: false, warnings: false },
  },
  recipient: { label: "" },
  draft: { slots: [] },
  case: { comparison: "" },
  preview: { all: false },
};

/** De qué trata cada formulario; nulo si ahora no trata de nada. */
export type Subjects = Readonly<Record<FormName, string | null>>;

const NONE: Subjects = {
  unlock: null,
  search: null,
  span: null,
  range: null,
  recipient: null,
  draft: null,
  case: null,
  preview: null,
};

type ScreenType = Screen["type"];
/**
 * De qué tratan los formularios en cada pantalla, con el almacén abierto. Una
 * entrada por pantalla: si el núcleo gana una, esto no compila hasta decidir
 * qué se escribe en ella.
 * - la búsqueda trata de la lista que produjo la búsqueda vigente;
 * - el tramo, del archivo en revisión, también mientras se confirma;
 * - las confirmaciones, de la revisión de ese tramo;
 * - la etiqueta, del borrador, también mientras se revisa su entrega;
 * - la selección, del borrador que se tiene delante;
 * - el identificador, del expediente abierto, y
 * - la confirmación de exponerlo todo, de la vista de consentimiento.
 */
const ON_SCREEN: {
  [K in ScreenType]: (screen: ScreenOf<K>) => Partial<Subjects>;
} = {
  home: () => NONE,
  unlock: () => NONE,
  cases: () => NONE,
  codes: () => NONE,
  scan: () => NONE,
  demo: () => NONE,
  import: (screen) => ({ search: `search:${screen.query}`, span: "import" }),
  range: () => ({ span: "import", range: "range" }),
  draft: () => ({ recipient: "draft", draft: "draft" }),
  preview: ({ preview }) => ({
    recipient: preview.purpose === "initial" ? "draft" : null,
    preview: `preview:${preview.id}`,
  }),
  case: (screen) => ({ case: `case:${screen.case.receipt_id}` }),
};

/** La entrada de `type`, aplicada a la proyección de esa misma pantalla. */
function onScreen<K extends ScreenType>(
  type: K,
  screen: ScreenOf<K>,
): Partial<Subjects> {
  return ON_SCREEN[type](screen);
}

/**
 * El sujeto de cada formulario en la proyección `view`. La frase trata del
 * almacén del modo que se va a abrir; con el almacén bloqueado no queda
 * ningún otro.
 */
export function subjectsOf(view: View): Subjects {
  const { screen } = view;
  const unlock = screen.type === "unlock" ? `unlock:${view.mode ?? ""}` : null;
  const open = view.locked ? NONE : onScreen(screen.type, screen);
  return { ...NONE, ...open, unlock };
}

const NAMES = Object.keys(EMPTY_FORMS).filter(
  (name): name is FormName => name in EMPTY_FORMS,
);

/**
 * Los formularios al pasar de tratar de `seen` a tratar de `next`: se vacía
 * cada uno cuyo sujeto ha cambiado. Sin cambios devuelve `forms` tal cual.
 */
export function settle(forms: Forms, seen: Subjects, next: Subjects): Forms {
  const stale = NAMES.filter((name) => seen[name] !== next[name]);
  if (stale.length === 0) return forms;
  return {
    ...forms,
    ...Object.fromEntries(stale.map((name) => [name, EMPTY_FORMS[name]])),
  };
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

/** Todos los formularios, vaciados según de qué trata la proyección vigente. */
export function useForms(view: View): FormSet {
  const [forms, setForms] = useState(EMPTY_FORMS);
  const [seen, setSeen] = useState(() => subjectsOf(view));
  // Durante el propio render: en un efecto, el vaciado podía llegar después de
  // una pulsación ya hecha sobre la pantalla nueva.
  const next = subjectsOf(view);
  const settled = settle(forms, seen, next);
  if (settled !== forms) {
    setSeen(next);
    setForms(settled);
  }
  const change = useCallback(
    <K extends FormName>(name: K, update: Update<K>) => {
      setForms((current) => patch(current, name, update));
    },
    [],
  );
  const form = <K extends FormName>(name: K): Form<K> => ({
    value: settled[name],
    set: (update) => {
      change(name, update);
    },
  });
  return {
    unlock: form("unlock"),
    search: form("search"),
    span: form("span"),
    range: form("range"),
    recipient: form("recipient"),
    draft: form("draft"),
    case: form("case"),
    preview: form("preview"),
  };
}
