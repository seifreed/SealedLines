import { act, renderHook } from "@testing-library/react";
import {
  casesOf,
  caseOf,
  demoOf,
  importOf,
  openView as wireOpenView,
  previewOf,
  received,
  viewOf as wireViewOf,
} from "../test/harness";

import {
  EMPTY_FORMS,
  settle,
  subjectsOf,
  useForms,
  type FormName,
  type Forms,
} from "./useForms";

/** Proyecciones tal como las recibe la interfaz. */
const openView = (...args: Parameters<typeof wireOpenView>) =>
  received(wireOpenView(...args));
const viewOf = (...args: Parameters<typeof wireViewOf>) =>
  received(wireViewOf(...args));

const filled: Forms = {
  unlock: { phrase: "frase sintética", confirmation: "frase sintética" },
  search: { query: "búsqueda ficticia" },
  span: { start: "4", end: "9" },
  range: {
    checks: { boundaries: true, participants: true, warnings: false },
  },
  recipient: { label: "Redacción A" },
  draft: { slots: [1, 3] },
  case: { comparison: "identificador ficticio" },
  preview: { all: true },
};

const draft = openView({ type: "draft", lines: [] }, "source");
const range = openView({ type: "range", lines: [], warnings: [] }, "source");
const imported = (query = "") => openView(importOf({ query }), "source");
const preview = (id: string, purpose: "initial" | "grant" = "initial") =>
  openView({ type: "preview", preview: previewOf({ id, purpose }) }, "source");
const file = (receipt_id: string) =>
  openView({ type: "case", case: caseOf({ receipt_id }) });
const unlock = (mode: "source" | "viewer") =>
  viewOf({ mode, screen: { type: "unlock", exists: true } });

/** Los formularios que se vacían al pasar de una proyección a otra. */
function emptied(
  from: Parameters<typeof subjectsOf>[0],
  to: Parameters<typeof subjectsOf>[0],
): FormName[] {
  const after = settle(filled, subjectsOf(from), subjectsOf(to));
  return (Object.keys(filled) as FormName[]).filter(
    (name) => after[name] !== filled[name],
  );
}

it("formularios: mientras la proyección trata de lo mismo no se toca nada", () => {
  for (const view of [draft, range, imported(), preview("a"), file("A")])
    expect(settle(filled, subjectsOf(view), subjectsOf(view))).toBe(filled);
});

it("formularios: lo vaciado queda como al principio", () => {
  const after = settle(filled, subjectsOf(file("A")), subjectsOf(file("B")));
  expect(after.case).toBe(EMPTY_FORMS.case);
});

it.each<
  [string, ReturnType<typeof openView>, ReturnType<typeof openView>, FormName[]]
>([
  ["otro expediente", file("A"), file("B"), ["case"]],
  ["otra vista de consentimiento", preview("a"), preview("b"), ["preview"]],
  ["otra búsqueda vigente", imported(""), imported("iris"), ["search"]],
  [
    "otra búsqueda igual de larga",
    imported("iris"),
    imported("otra"),
    ["search"],
  ],
  [
    "la revisión del tramo, que conserva el tramo",
    imported(),
    range,
    ["search", "range"],
  ],
  ["la vuelta a cambiar el tramo", range, imported(), ["search", "range"]],
  [
    "el borrador, que ya no es ese archivo",
    range,
    draft,
    ["span", "range", "recipient", "draft"],
  ],
  [
    "la revisión de la entrega, que conserva la etiqueta",
    draft,
    preview("a"),
    ["draft", "preview"],
  ],
  [
    "una ampliación, que no es de ese borrador",
    draft,
    preview("a", "grant"),
    ["recipient", "draft", "preview"],
  ],
  [
    "el bloqueo, que solo deja la frase por escribir",
    imported(),
    unlock("source"),
    ["unlock", "search", "span"],
  ],
  ["el almacén del otro modo", unlock("source"), unlock("viewer"), ["unlock"]],
])(
  "formularios: al pasar a %s se vacía solo lo que deja de tratarse",
  (_, from, to, names) => {
    expect(emptied(from, to)).toEqual(names);
  },
);

it("formularios: con el almacén bloqueado no queda nada más que la frase", () => {
  const locked = viewOf({
    mode: "source",
    screen: { type: "draft", lines: [] },
  });
  expect(emptied(draft, locked)).toEqual(["recipient", "draft"]);
  expect(subjectsOf(viewOf()).unlock).toBeNull();
});

it("formularios: cada uno cambia solo lo suyo, con un valor o a partir del anterior", () => {
  const { result, rerender } = renderHook(({ view }) => useForms(view), {
    initialProps: { view: draft },
  });
  expect(result.current.draft.value).toEqual(EMPTY_FORMS.draft);
  act(() => {
    result.current.recipient.set({ label: "Redacción A" });
    result.current.draft.set((old) => ({ slots: [...old.slots, 2] }));
    result.current.draft.set((old) => ({ slots: [...old.slots, 5] }));
  });
  expect(result.current.recipient.value).toEqual({ label: "Redacción A" });
  expect(result.current.draft.value).toEqual({ slots: [2, 5] });
  expect(result.current.unlock.value).toBe(EMPTY_FORMS.unlock);
  // La selección no sobrevive a la revisión de la entrega; la etiqueta, sí.
  rerender({ view: preview("a") });
  expect(result.current.draft.value).toEqual({ slots: [] });
  expect(result.current.recipient.value).toEqual({ label: "Redacción A" });
  rerender({ view: file("A") });
  expect(result.current.recipient.value).toEqual({ label: "" });
});

it("formularios: el vaciado ya está hecho en el mismo render que trae la proyección nueva", () => {
  const seen: string[] = [];
  const { result, rerender } = renderHook(
    ({ view }) => {
      const forms = useForms(view);
      seen.push(forms.case.value.comparison);
      return forms;
    },
    { initialProps: { view: file("A") } },
  );
  act(() => {
    result.current.case.set({ comparison: "identificador de A" });
  });
  seen.length = 0;
  rerender({ view: file("B") });
  expect(seen).not.toContain("identificador de A");
});

it.each([
  [
    "los códigos",
    openView({ type: "codes", kind: "initial", bytes: 0, frames: [] }),
  ],
  ["el lector", openView({ type: "scan", received: 0, total: 0 })],
  ["el inicio", openView({ type: "home" })],
  ["el ejemplo", openView(demoOf("delivered"))],
  ["la lista", openView(casesOf())],
])("formularios: en %s no se escribe nada que conservar", (_, view) => {
  expect(Object.values(subjectsOf(view))).toEqual(
    Object.keys(EMPTY_FORMS).map(() => null),
  );
});

it("formularios: la frase trata del almacén del modo que se abre, esté como esté la sesión", () => {
  const open = openView({ type: "unlock", exists: true }, "source");
  expect(subjectsOf(open)).toEqual(subjectsOf(unlock("source")));
  expect(subjectsOf(open).unlock).not.toBe(subjectsOf(unlock("viewer")).unlock);
});
