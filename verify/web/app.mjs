// Página de comprobación: elige archivos, llama al mismo núcleo que la línea de órdenes y pinta
// el resultado. No usa red, almacenamiento ni HTML interpretado. Todo lo que se ve sale de `paint`
// a partir del estado: el idioma, los archivos elegidos, la referencia escrita y la sesión. Los
// controles solo avisan de lo que hace la persona; ninguna decisión se lee del DOM.
import { validators } from "sealedlines:validators";
import { createVerifier } from "../chain.mjs";
import { VerifyError, diagnosis } from "../errors.mjs";
import { checkFileSize, readChainFiles } from "../files.mjs";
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
 * @import { Make } from "./dom.mjs"
 * @import { Session, Verdict } from "./session.mjs"
 * @import { Language, Texts } from "./texts.mjs"
 * @import { TextDisplay } from "./view.mjs"
 */

/** Casillas de archivo, en el orden de la cadena: inicial, petición y ampliación. */
const SLOTS = /** @type {const} */ (["initial", "request", "grant"]);
/** Lo que recibe el foco tras repintar el resultado: el veredicto nuevo o el botón pulsado. */
const VERDICT_TITLE = "h3";
const TEXT_TOGGLE = "button[aria-expanded]";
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
 * @returns {Promise<Uint8Array>}
 * @throws {VerifyError} `E_READ` o `E_SIZE`.
 */
async function bytesOf(file) {
  checkFileSize(file.size);
  try {
    return new Uint8Array(await file.arrayBuffer());
  } catch {
    // El motivo que da el navegador puede nombrar rutas, y la página no tiene dónde guardarlo.
    throw new VerifyError("E_READ");
  }
}

/**
 * El navegador tiene lo que usa el verificador y puede faltar con el guion ya en marcha. Lo que
 * las bibliotecas necesitan nada más cargarse (`TextDecoder`) no se mira aquí: sin ello el guion
 * no llega a arrancar.
 */
const supported = () =>
  typeof crypto === "object" &&
  typeof crypto.subtle === "object" &&
  typeof String.prototype.isWellFormed === "function" &&
  typeof Blob.prototype.arrayBuffer === "function";

/**
 * Lee los archivos elegidos, comprueba la cadena y devuelve el veredicto. Nunca rechaza.
 * @param {readonly (File | null)[]} files Inicial, petición y ampliación.
 * @param {string} expected Referencia escrita por la persona; vacía si no hay.
 * @returns {Promise<Verdict>}
 */
async function verdictFor(files, expected) {
  try {
    const { initial, request, grant } = await readChainFiles(files, bytesOf);
    // Un campo en blanco es no haber escrito referencia; la que haya la coteja el núcleo.
    const reference = expected.trim() === "" ? null : expected;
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
 * @param {Session} session
 * @param {() => void} toggleText Pide mostrar u ocultar alias y texto.
 * @returns {HTMLElement[]}
 */
function outcomeView(make, texts, session, toggleText) {
  const outcome = session.outcome();
  switch (outcome.kind) {
    case "valid": {
      /** @type {TextDisplay} */
      const text = { shown: session.textShown(), toggle: toggleText };
      return resultView(make, texts, outcome.result, text);
    }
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
 * Lo que se suelta sobre una casilla fuera de la zona lo recibe la propia casilla, como en
 * cualquier formulario: un archivo en las de petición y ampliación, y texto en la de referencia.
 * Un archivo sobre la referencia no: el navegador lo abriría en lugar de la página.
 * @param {DragEvent} event `dragover` o `drop`.
 * @param {HTMLElement} zone
 * @returns {boolean}
 */
function fieldTakesDrop(event, zone) {
  const { target, dataTransfer } = event;
  if (!(target instanceof HTMLInputElement) || zone.contains(target))
    return false;
  return target.type === "file" || !dataTransfer?.types.includes("Files");
}

/**
 * Soltar un archivo en la zona lo elige; soltarlo fuera de una casilla no sustituye la página
 * por él. La zona solo admite un archivo: si se sueltan varios se toma el primero y se avisa a
 * quien elige de que los demás quedaron fuera, para que lo diga la página.
 * @param {HTMLElement} zone
 * @param {(file: File, several: boolean) => void} choose
 */
function acceptDrops(zone, choose) {
  /** @param {DragEvent} event */
  const guard = (event) => {
    if (!fieldTakesDrop(event, zone)) event.preventDefault();
  };
  window.addEventListener("dragover", guard);
  window.addEventListener("drop", guard);
  zone.addEventListener("drop", (event) => {
    const [file, ...others] = event.dataTransfer?.files ?? [];
    if (file) choose(file, others.length > 0);
  });
}

/**
 * Lo que la página sabe en un momento dado. Todo lo que se ve se pinta a partir de aquí.
 * @typedef {object} State
 * @property {Language} language Idioma elegido; no se guarda entre visitas.
 * @property {(File | null)[]} files Inicial, petición y ampliación.
 * @property {boolean} several El archivo inicial se soltó junto a otros que no se tomaron.
 * @property {string} expected Referencia escrita por la persona; vacía si no hay.
 * @property {Session} session Comprobación vigente, su resultado y si se ven los mensajes.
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
    const text = Reflect.get(texts, String(element.getAttribute("data-text")));
    if (typeof text === "string") setText(element, text);
  }
}

/**
 * Pinta la página entera para un estado.
 * @param {Controls} page
 * @param {Make} make
 * @param {State} state
 * @param {() => void} toggleText Pide mostrar u ocultar alias y texto.
 */
function paint(page, make, state, toggleText) {
  const { language, files, several, expected, session, ready } = state;
  const texts = TEXTS[language];
  const checking = session.outcome().kind === "checking";
  const [initial] = files;
  paintTexts(language, texts);
  page.language.value = language;
  // Solo se escribe si difiere: mientras la persona teclea, el campo ya dice lo mismo.
  if (page.expected.value !== expected) page.expected.value = expected;
  setText(
    page.chosen,
    initial
      ? fill(several ? texts.chosenAmongSeveral : texts.chosen, {
          name: safeText(initial.name),
        })
      : "",
  );
  setText(page.check, checking ? texts.checking : texts.check);
  page.check.disabled = !ready || !initial || checking;
  const view = ready
    ? outcomeView(make, texts, session, toggleText)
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
      // El aviso habla del archivo inicial que se soltó: otro inicial lo deja sin objeto.
      if (i === 0) state.several = false;
      changed();
    });
  });
  page.expected.addEventListener("input", () => {
    state.expected = page.expected.value;
    changed();
  });
  page.reset.addEventListener("click", () => {
    // Una casilla de archivo no se puede pintar desde el estado: solo admite que la vacíen.
    for (const input of page.files) input.value = "";
    state.files.fill(null);
    state.expected = "";
    changed();
  });
  acceptDrops(page.drop, (file, several) => {
    // La casilla deja de nombrar un archivo anterior: manda el que se ha soltado.
    const [initial] = page.files;
    if (initial) initial.value = "";
    state.files[0] = file;
    state.several = several;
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
    files: SLOTS.map(() => null),
    several: false,
    expected: "",
    session: createSession(),
    ready: supported(),
  };
  const repaint = () => paint(page, make, state, toggleText);
  /**
   * Deja el foco en un elemento del resultado, que al repintar se sustituye entero.
   * @param {string} selector
   */
  const focusOn = (selector) => {
    const target = page.result.querySelector(selector);
    if (target instanceof HTMLElement) target.focus();
  };
  const toggleText = () => {
    state.session.toggleText();
    repaint();
    // El botón pulsado ya no existe: el foco pasa al que lo sustituye.
    focusOn(TEXT_TOGGLE);
  };
  const run = async () => {
    const settle = state.session.begin();
    repaint();
    const verdict = await verdictFor([...state.files], state.expected);
    // Un veredicto de una entrada que ya no es la actual se descarta sin pintarlo.
    if (!settle(verdict)) return;
    repaint();
    focusOn(VERDICT_TITLE);
  };

  listLanguages(page.language, make);
  listen(page, state, repaint);
  page.check.addEventListener("click", () => void run());
  // Al salir de la página, el navegador puede guardarla tal como está y devolverla con «atrás»:
  // los mensajes se ocultan antes, y verlos de nuevo vuelve a pedirse.
  window.addEventListener("pagehide", () => {
    state.session.hideText();
    repaint();
  });
  repaint();
  // La plantilla oculta lo que sin guion no tendría rótulos; ya los tiene.
  for (const element of document.querySelectorAll("[data-needs-script]"))
    if (element instanceof HTMLElement) element.hidden = false;
  document.documentElement.dataset.ready = String(state.ready);
}

main();
