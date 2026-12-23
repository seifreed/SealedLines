// Reglas del núcleo que la interfaz repite porque la proyección IPC no las
// envía. Están todas aquí, con nombre, para poder retirarlas de una en una
// cuando el núcleo añada el campo que las sustituye.
import type {
  Comparison,
  ImportProfile,
  Line,
  RequestState,
} from "../ipc/types";

/** Filas por página que devuelve el núcleo: una página llena puede tener otra. */
export const PAGE_SIZE = 100;
/** Una página incompleta es la última. */
export const hasNextPage = (count: number): boolean => count >= PAGE_SIZE;

/** Longitud mínima de una frase de almacén, en caracteres. */
export const PHRASE_MIN_CHARS = 15;
/** Tamaño máximo de una frase de almacén, en bytes. */
export const PHRASE_MAX_BYTES = 512;
/** Longitud máxima de la etiqueta privada del destinatario. */
export const LABEL_MAX_CHARS = 64;

/** Palabra con la que el núcleo avisa de caracteres invisibles. */
const INVISIBLE_MARK = "invisibles";
/** Alguno de los avisos del registro habla de caracteres invisibles. */
export const warnsOfInvisible = (warnings: readonly string[]): boolean =>
  warnings.some((warning) => warning.includes(INVISIBLE_MARK));

/** Una discrepancia en el cotejo pausa peticiones, ampliaciones y lecturas. */
export const exchangesPaused = (comparison: Comparison | null): boolean =>
  comparison === "discrepancia";
/** Solo una petición pendiente se puede cancelar. */
export const canCancelRequest = (state: RequestState): boolean =>
  state === "pendiente";
/** Solo una petición cancelada se puede reactivar. */
export const canReactivateRequest = (state: RequestState): boolean =>
  state === "cancelada";

/** Por qué se puede, o no, pedir la posición anterior a una visible. */
export type PreviousRequest = "eligible" | "start" | "visible";
/** Solo se pide el anterior si existe en el tramo y sigue privado. */
export function previousRequest(
  lines: readonly Line[],
  position: number,
): PreviousRequest {
  const previous = lines.find((line) => line.position === position - 1);
  if (!previous) return "start";
  return previous.kind === "private" ? "eligible" : "visible";
}

/** Un chat de Telegram no tiene líneas de archivo que citar. */
export const citesFileLines = (profile: ImportProfile): boolean =>
  profile !== "telegram";

/** Nombre con el que el núcleo llama a la salida de la entrega inicial. */
const INITIAL_OPERATION = "initial";
export const isInitialOperation = (operation: string): boolean =>
  operation === INITIAL_OPERATION;

/** Un borrador se puede revisar con etiqueta y al menos una posición. */
export const canPreviewDraft = (
  label: string,
  slots: readonly number[],
): boolean => label.trim() !== "" && slots.length > 0;

/** Posiciones del ejemplo ficticio: la ya autorizada y la que se propone. */
export const DEMO_AUTHORIZED: readonly number[] = [3];
export const DEMO_PROPOSED: readonly number[] = [2];

/** Códigos estables con los que el núcleo dice que no pudo leer un archivo. */
export const IMPORT_READ_FAILURES = [
  "IMP_INPUT",
  "IMP_ENCODING",
  "IMP_HEADER",
  "IMP_JSON",
  "IMP_SIZE",
  "IMP_COUNT",
] as const;
export type ImportReadFailure = (typeof IMPORT_READ_FAILURES)[number];
/** El código, si es de un fallo de lectura que merece la ayuda de exportación. */
export function importReadFailure(
  code: string | null,
): ImportReadFailure | null {
  return IMPORT_READ_FAILURES.find((known) => known === code) ?? null;
}
