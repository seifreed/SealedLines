// Página de comprobación: elige archivos, llama al mismo `verifyChain` que la línea de órdenes
// y pinta el resultado. No usa red, almacenamiento ni HTML interpretado.
import { CODES, MAX_FILE, VerifyError, verifyChain } from "../verify.mjs";
import { builder } from "./dom.mjs";
import { FALLBACK, TEXTS, fill } from "./texts.mjs";
import { failureView, resultView } from "./view.mjs";

/**
 * @import { ErrorCode, FileIndex } from "../errors.mjs"
 * @import { Texts } from "./texts.mjs"
 */

/** Casillas de archivo, en el orden de la cadena: inicial, petición y ampliación. */
const SLOTS = /** @type {const} */ (["initial", "request", "grant"]);
const FILE_INDEXES = /** @type {const} */ ([1, 2, 3]);

/**
 * @template {HTMLElement} T
 * @param {string} id
 * @param {new () => T} type
 * @returns {T}
 */
function byId(id, type) {
  const element = document.getElementById(id);
  if (!(element instanceof type)) throw new Error("Página incompleta");
  return element;
}

/**
 * Textos del idioma de la página; castellano si no hay catálogo para él.
 * @returns {Texts}
 */
function pageTexts() {
  const language = document.documentElement.lang;
  return TEXTS[language] ?? FALLBACK;
}

/**
 * Bytes de un archivo elegido, con el mismo límite que la línea de órdenes.
 * @param {File} file
 * @param {FileIndex} index Posición en la cadena, para atribuir el fallo.
 * @returns {Promise<Uint8Array>}
 */
async function bytesOf(file, index) {
  try {
    if (file.size > MAX_FILE) throw new VerifyError("E_SIZE");
    return new Uint8Array(await file.arrayBuffer());
  } catch (cause) {
    const error =
      cause instanceof VerifyError
        ? cause
        : new VerifyError("E_READ", { cause });
    error.file ??= index;
    throw error;
  }
}

/**
 * Código y archivo que se comunican; lo que no sea un rechazo conocido es un fallo interno.
 * @param {unknown} error
 * @returns {{ code: ErrorCode, file: number | null }}
 */
const diagnosis = (error) =>
  error instanceof VerifyError && CODES.includes(error.code)
    ? { code: error.code, file: error.file }
    : { code: "E_INTERNAL", file: null };

/** El navegador tiene lo que usa el verificador. */
const supported = () =>
  typeof crypto === "object" &&
  typeof crypto.subtle === "object" &&
  typeof "".isWellFormed === "function" &&
  typeof TextDecoder === "function" &&
  typeof Blob.prototype.arrayBuffer === "function";

/**
 * Lee los archivos elegidos y comprueba la cadena.
 * @param {(File | null)[]} files Inicial, petición y ampliación.
 * @param {string} expected Referencia escrita por la persona; vacía si no hay.
 */
async function verified(files, expected) {
  const [initial, request, grant] = await Promise.all(
    FILE_INDEXES.map((index) => {
      const file = files[index - 1];
      return file ? bytesOf(file, index) : null;
    }),
  );
  if (!initial) throw new VerifyError("E_USAGE");
  return verifyChain(initial, request, grant, expected.trim() || null);
}

/**
 * Soltar un archivo en la zona lo elige; soltarlo fuera no sustituye la página por él.
 * @param {(file: File) => void} choose
 */
function acceptDrops(choose) {
  for (const type of ["dragover", "drop"])
    window.addEventListener(type, (event) => event.preventDefault());
  byId("drop", HTMLElement).addEventListener("drop", (event) => {
    const [file] = event.dataTransfer?.files ?? [];
    if (file) choose(file);
  });
}

/** @param {Texts} texts */
function start(texts) {
  const make = builder(document);
  const result = byId("result", HTMLElement);
  const check = byId("check", HTMLButtonElement);
  const expected = byId("expected", HTMLInputElement);
  const chosen = byId("chosen", HTMLElement);
  const inputs = SLOTS.map((slot) => byId(slot, HTMLInputElement));
  /** @type {(File | null)[]} */
  const files = [null, null, null];

  /** @param {File | null} file */
  const choose = (file) => {
    files[0] = file;
    chosen.textContent = file ? fill(texts.chosen, { name: file.name }) : "";
    check.disabled = file === null;
  };
  /** @param {HTMLElement[]} view */
  const show = (view) => {
    result.replaceChildren(...view);
    result.querySelector("h3")?.focus();
  };
  const run = async () => {
    check.disabled = true;
    check.textContent = texts.checking;
    try {
      show(resultView(make, texts, await verified(files, expected.value)));
    } catch (error) {
      const { code, file } = diagnosis(error);
      show(failureView(make, texts, code, file));
    } finally {
      check.textContent = texts.check;
      check.disabled = files[0] === null;
    }
  };
  const reset = () => {
    for (const input of inputs) input.value = "";
    files.fill(null);
    expected.value = "";
    choose(null);
    result.replaceChildren(make("p", "", texts.noResult));
  };

  inputs.forEach((input, i) => {
    input.addEventListener("change", () => {
      const file = input.files?.[0] ?? null;
      if (i === 0) choose(file);
      else files[i] = file;
    });
  });
  check.addEventListener("click", () => void run());
  byId("reset", HTMLButtonElement).addEventListener("click", reset);
  acceptDrops((file) => {
    // La casilla deja de nombrar un archivo anterior: manda el que se ha soltado.
    byId("initial", HTMLInputElement).value = "";
    choose(file);
  });
  reset();
}

function main() {
  const texts = pageTexts();
  document.title = texts.title;
  for (const element of document.querySelectorAll("[data-text]")) {
    const text = Reflect.get(texts, element.getAttribute("data-text") ?? "");
    if (typeof text === "string") element.textContent = text;
  }
  if (supported()) start(texts);
  else byId("result", HTMLElement).textContent = texts.unsupported;
  document.documentElement.dataset.ready = String(supported());
}

main();
