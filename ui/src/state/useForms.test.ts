import { act, renderHook } from "@testing-library/react";
import {
  openView as wireOpenView,
  received,
  viewOf as wireViewOf,
} from "../test/harness";

import {
  EMPTY_FORMS,
  afterLock,
  afterScreenChange,
  settle,
  useForms,
  type Forms,
} from "./useForms";

/** Proyecciones tal como las recibe la interfaz. */
const openView = (...args: Parameters<typeof wireOpenView>) =>
  received(wireOpenView(...args));
const viewOf = (...args: Parameters<typeof wireViewOf>) =>
  received(wireViewOf(...args));

const filled: Forms = {
  unlock: { phrase: "frase sintética", confirmation: "frase sintética" },
  import: { query: "búsqueda ficticia", start: 4, end: 9 },
  range: {
    checks: { boundaries: true, participants: true, warnings: false },
  },
  draft: { label: "Redacción A", slots: [1, 3] },
  case: { comparison: "identificador ficticio" },
  preview: { all: true },
};

it("formularios: otra pantalla descarta selecciones y confirmaciones, no lo escrito", () => {
  expect(afterScreenChange(filled, "cases")).toEqual({
    ...filled,
    import: { query: "", start: 4, end: 9 },
    range: {
      checks: { boundaries: false, participants: false, warnings: false },
    },
    draft: { label: "Redacción A", slots: [] },
    preview: { all: false },
  });
  // Dentro de la importación la búsqueda se conserva.
  expect(afterScreenChange(filled, "import").import).toEqual(filled.import);
});

it("formularios: el bloqueo borra todo texto escrito y conserva el tramo", () => {
  expect(afterLock(filled)).toEqual({
    ...filled,
    unlock: { phrase: "", confirmation: "" },
    import: { query: "", start: 4, end: 9 },
    draft: { label: "", slots: [1, 3] },
    case: { comparison: "" },
  });
});

it("formularios: sin cambio de pantalla ni de bloqueo no se toca nada", () => {
  const view = openView({ type: "draft", lines: [] }, "source");
  const seen = { screen: "draft", locked: false, mode: "source" } as const;
  expect(settle(filled, seen, view)).toBe(filled);
  // Desbloquear no borra; bloquear o cambiar de modo estando bloqueado, sí.
  expect(settle(filled, { ...seen, locked: true }, view)).toBe(filled);
  const locked = viewOf({
    screen: { type: "draft", lines: [] },
    mode: "source",
  });
  expect(settle(filled, seen, locked)).toEqual(afterLock(filled));
  expect(
    settle(filled, { ...seen, locked: true, mode: "viewer" }, locked),
  ).toEqual(afterLock(filled));
});

it("formularios: cada pantalla cambia solo lo suyo, con un valor o a partir del anterior", () => {
  const { result, rerender } = renderHook(({ view }) => useForms(view), {
    initialProps: { view: openView({ type: "draft", lines: [] }, "source") },
  });
  expect(result.current.draft.value).toEqual(EMPTY_FORMS.draft);
  act(() => {
    result.current.draft.set({ label: "Redacción A" });
    result.current.draft.set((old) => ({ slots: [...old.slots, 2] }));
    result.current.draft.set((old) => ({ slots: [...old.slots, 5] }));
    result.current.import.set({ start: 7 });
  });
  expect(result.current.draft.value).toEqual({
    label: "Redacción A",
    slots: [2, 5],
  });
  expect(result.current.import.value).toEqual({
    query: "",
    start: 7,
    end: null,
  });
  expect(result.current.unlock.value).toBe(EMPTY_FORMS.unlock);
  rerender({
    view: openView(
      { type: "cases", page: 0, cases: [], has_next: false },
      "source",
    ),
  });
  expect(result.current.draft.value).toEqual({
    label: "Redacción A",
    slots: [],
  });
  rerender({ view: viewOf() });
  expect(result.current.draft.value.label).toBe("");
  expect(result.current.import.value.start).toBe(7);
});
