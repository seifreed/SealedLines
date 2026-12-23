// Página de comprobación: elige archivos, llama al mismo núcleo que la línea de órdenes y pinta
// el resultado. No usa red, almacenamiento ni HTML interpretado. Todo lo que se ve sale de `paint`
// a partir del estado: el idioma, los archivos elegidos y la sesión.
import { validators } from "sealedlines:validators";
import { createVerifier } from "../chain.mjs";
import {
  FILE_INDEXES,
  VerifyError,
  checkFileSize,
  diagnosis,
  inFileAsync,
} from "../errors.mjs";
import { builder, safeText } from "./dom.mjs";
import { createSession } from "./session.mjs";
import {
  LANGUAGES,
  LANGUAGE_NAMES,
  TEXTS,
  fill,
  preferredLanguage,
  toLanguage,
} from "./texts.mjs";
import { failureView, resultView } from "./view.mjs";

/**
 * @import { FileIndex } from "../errors.mjs"
 * @import { Make } from "./dom.mjs"
 * @import { Outcome, Session, Verdict } from "./session.mjs"
 * @import { Language, Texts } from "./texts.mjs"
 */

/** Casillas de archivo, en el orden de la cadena: inicial, petición y ampliación. */
const SLOTS = /** @type {const} */ (["initial", "request", "grant"]);
/** Adaptador de navegador: el núcleo con los contratos compilados al construir la página. */
const verifier = createVerifier(validators);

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

/** Elementos fijos de la página con los que trabaja el guion. */
const controls = () => ({
  language: byId("language", HTMLSelectElement),
  files: SLOTS.map((slot) => byId(slot, HTMLInputElement)),
  expected: byId("expected", HTMLInputElement),
  chosen: byId("chosen", HTMLElement),
  drop: byId("drop", HTMLElement),
  check: byId("check", HTMLButtonElement),
  reset: byId("reset", HTMLButtonElement),
  result: byId("result", HTMLElement),
});

/** @typedef {ReturnType<typeof controls>} Controls */

/**
 * Bytes de un archivo elegido, con el mismo límite que la línea de órdenes.
 * @param {File} file
 * @param {FileIndex} index Posición en la cadena, para atribuir el fallo.
 * @returns {Promise<Uint8Array>}
 */
const bytesOf = (file, index) =>
  inFileAsync(index, async () => {
    checkFileSize(file.size);
    try {
      return new Uint8Array(await file.arrayBuffer());
    } catch (cause) {
      throw new VerifyError("E_READ", { cause });
    }
  });

/** El navegador tiene lo que usa el verificador. */
const supported = () =>
  typeof crypto === "object" &&
  typeof crypto.subtle === "object" &&
  typeof "".isWellFormed === "function" &&
  typeof TextDecoder === "function" &&
  typeof Blob.prototype.arrayBuffer === "function";

/**
 * Lee los archivos elegidos, comprueba la cadena y devuelve el veredicto. Nunca rechaza.
 * @param {readonly (File | null)[]} files Inicial, petición y ampliación.
 * @param {string} expected Referencia escrita por la persona; vacía si no hay.
 * @returns {Promise<Verdict>}
 */
async function verdictFor(files, expected) {
  try {
    const [initial, request, grant] = await Promise.all(
      FILE_INDEXES.map((index) => {
        const file = files[index - 1];
        return file ? bytesOf(file, index) : null;
      }),
    );
    if (!initial) throw new VerifyError("E_USAGE");
    const reference = expected.trim() || null;
    return {
      kind: "valid",
      result: await verifier.verifyChain(initial, request, grant, reference),
    };
  } catch (error) {
    return { kind: "rejected", ...diagnosis(error) };
  }
}

/**
 * Contenido del paso del resultado para un estado de la sesión.
 * @param {Make} make
 * @param {Texts} texts
 * @param {Outcome} outcome
 * @returns {HTMLElement[]}
 */
function outcomeView(make, texts, outcome) {
  switch (outcome.kind) {
    case "valid":
      return resultView(make, texts, outcome.result);
    case "rejected":
      return failureView(make, texts, outcome.code, outcome.file);
    case "checking":
      return [make("p", "", texts.checking)];
    case "idle":
      return [make("p", "", texts.noResult)];
  }
}

/**
 * Rellena el selector: cada idioma con su propio nombre y marcado con su código.
 * @param {HTMLSelectElement} select
 * @param {Make} make
 */
function listLanguages(select, make) {
  for (const code of LANGUAGES) {
    const option = make("option", "", LANGUAGE_NAMES[code]);
    option.value = code;
    option.lang = code;
    select.append(option);
  }
}

/**
 * Soltar un archivo en la zona lo elige; soltarlo fuera no sustituye la página por él.
 * @param {HTMLElement} zone
 * @param {(file: File) => void} choose
 */
function acceptDrops(zone, choose) {
  for (const type of ["dragover", "drop"])
    window.addEventListener(type, (event) => event.preventDefault());
  zone.addEventListener("drop", (event) => {
    const [file] = event.dataTransfer?.files ?? [];
    if (file) choose(file);
  });
}

/**
 * Lo que la página sabe en un momento dado. Todo lo que se ve se pinta a partir de aquí.
 * @typedef {object} State
 * @property {Language} language Idioma elegido; no se guarda entre visitas.
 * @property {(File | null)[]} files Inicial, petición y ampliación.
 * @property {Session} session Comprobación vigente y su resultado.
 * @property {boolean} ready El navegador puede comprobar recibos.
 */

/**
 * Escribe un texto solo si cambia: repintar no hace que un lector de pantalla repita lo que ya
 * anunció una región viva, como el nombre del archivo elegido.
 * @param {Element} element
 * @param {string} text
 */
function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

/**
 * Textos fijos de la página, su título y el idioma que declara.
 * @param {Language} language
 * @param {Texts} texts
 */
function paintTexts(language, texts) {
  document.documentElement.lang = language;
  document.title = texts.title;
  for (const element of document.querySelectorAll("[data-text]")) {
    const text = Reflect.get(texts, element.getAttribute("data-text") ?? "");
    if (typeof text === "string") setText(element, text);
  }
}

/**
 * Pinta la página entera para un estado.
 * @param {Controls} page
 * @param {Make} make
 * @param {State} state
 */
function paint(page, make, { language, files, session, ready }) {
  const texts = TEXTS[language];
  const outcome = session.outcome();
  const checking = outcome.kind === "checking";
  const [initial] = files;
  paintTexts(language, texts);
  page.language.value = language;
  setText(
    page.chosen,
    initial ? fill(texts.chosen, { name: safeText(initial.name) }) : "",
  );
  setText(page.check, checking ? texts.checking : texts.check);
  page.check.disabled = !ready || !initial || checking;
  const view = ready
    ? outcomeView(make, texts, outcome)
    : [make("p", "", texts.unsupported)];
  page.result.replaceChildren(...view);
}

/**
 * Conecta los controles con el estado. Cualquier cambio de archivos o de referencia invalida el
 * resultado que hubiera: ya no habla de la entrada que se ve.
 * @param {Controls} page
 * @param {State} state
 * @param {() => void} repaint
 */
function listen(page, state, repaint) {
  const changed = () => {
    state.session.invalidate();
    repaint();
  };
  page.language.addEventListener("change", () => {
    state.language = toLanguage(page.language.value) ?? state.language;
    repaint();
  });
  page.files.forEach((input, i) => {
    input.addEventListener("change", () => {
      state.files[i] = input.files?.[0] ?? null;
      changed();
    });
  });
  page.expected.addEventListener("input", changed);
  page.reset.addEventListener("click", () => {
    for (const input of page.files) input.value = "";
    state.files.fill(null);
    page.expected.value = "";
    changed();
  });
  acceptDrops(page.drop, (file) => {
    // La casilla deja de nombrar un archivo anterior: manda el que se ha soltado.
    const [initial] = page.files;
    if (initial) initial.value = "";
    state.files[0] = file;
    changed();
  });
}

function main() {
  const make = builder(document);
  const page = controls();
  /** @type {State} */
  const state = {
    // Cada vez que se abre la página se parte del idioma que prefiere el navegador.
    language: preferredLanguage(navigator.languages),
    files: [null, null, null],
    session: createSession(),
    ready: supported(),
  };
  const repaint = () => paint(page, make, state);
  const run = async () => {
    const settle = state.session.begin();
    repaint();
    const verdict = await verdictFor([...state.files], page.expected.value);
    // Un veredicto de una entrada que ya no es la actual se descarta sin pintarlo.
    if (!settle(verdict)) return;
    repaint();
    page.result.querySelector("h3")?.focus();
  };

  listLanguages(page.language, make);
  listen(page, state, repaint);
  page.check.addEventListener("click", () => void run());
  repaint();
  document.documentElement.dataset.ready = String(state.ready);
}

main();
