import { hidden, revealed } from "../test/harness";
import {
  IMPORT_READ_FAILURES,
  LABEL_MAX_CHARS,
  PAGE_SIZE,
  PHRASE_MAX_BYTES,
  PHRASE_MIN_CHARS,
  canCancelRequest,
  canPreviewDraft,
  canReactivateRequest,
  citesFileLines,
  exchangesPaused,
  hasNextPage,
  importReadFailure,
  isInitialOperation,
  previousRequest,
  warnsOfInvisible,
} from "./rules";

it("reglas: los límites repiten los del núcleo", () => {
  expect([
    PAGE_SIZE,
    PHRASE_MIN_CHARS,
    PHRASE_MAX_BYTES,
    LABEL_MAX_CHARS,
  ]).toEqual([100, 15, 512, 64]);
});

it("reglas: solo una página llena puede tener otra detrás", () => {
  expect([0, 99, 100, 101].map(hasNextPage)).toEqual([
    false,
    false,
    true,
    true,
  ]);
});

it("reglas: el aviso de caracteres invisibles se reconoce por su palabra", () => {
  expect(warnsOfInvisible([])).toBe(false);
  expect(warnsOfInvisible(["Aviso ficticio"])).toBe(false);
  expect(
    warnsOfInvisible(["Aviso ficticio", "Contiene caracteres invisibles"]),
  ).toBe(true);
});

it("reglas: solo la discrepancia pausa los intercambios", () => {
  expect(
    ([null, "pendiente", "cotejado", "discrepancia"] as const).map(
      exchangesPaused,
    ),
  ).toEqual([false, false, false, true]);
});

it("reglas: una petición pendiente se cancela y una cancelada se reactiva", () => {
  const states = ["satisfecha", "pendiente", "cancelada"] as const;
  expect(states.map(canCancelRequest)).toEqual([false, true, false]);
  expect(states.map(canReactivateRequest)).toEqual([false, false, true]);
});

it("reglas: el anterior se pide si existe en el tramo y sigue privado", () => {
  const lines = [
    revealed(4, "A", "Inicio ficticio"),
    revealed(5, "B", "Texto ficticio"),
    hidden(6),
    revealed(7, "A", "Texto ficticio"),
  ];
  expect(previousRequest(lines, 4)).toBe("start");
  expect(previousRequest(lines, 5)).toBe("visible");
  expect(previousRequest(lines, 7)).toBe("eligible");
});

it("reglas: solo Telegram carece de líneas de archivo", () => {
  expect((["android", "ios", "telegram"] as const).map(citesFileLines)).toEqual(
    [true, true, false],
  );
});

it("reglas: la salida inicial se reconoce por su nombre exacto", () => {
  expect(["initial", "Initial", "op-1", ""].map(isInitialOperation)).toEqual([
    true,
    false,
    false,
    false,
  ]);
});

it("reglas: un borrador necesita etiqueta con contenido y alguna posición", () => {
  expect(canPreviewDraft("Redacción A", [1])).toBe(true);
  expect(canPreviewDraft("   ", [1])).toBe(false);
  expect(canPreviewDraft("Redacción A", [])).toBe(false);
});

it("reglas: solo los fallos de lectura conocidos merecen la ayuda de exportación", () => {
  expect(IMPORT_READ_FAILURES.map(importReadFailure)).toEqual(
    IMPORT_READ_FAILURES,
  );
  expect(
    [null, "", "IMP_BARRIER", "imp_header", "toString"].map(importReadFailure),
  ).toEqual([null, null, null, null, null]);
});
