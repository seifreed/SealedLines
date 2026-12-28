// Arnés de la página construida: la abre en jsdom, elige archivos como lo haría una persona y
// lee del DOM lo que se ve. jsdom no trae WebCrypto: se le presta el de Node, que es el mismo
// estándar que implementan los navegadores.
import assert from "node:assert/strict";
import { webcrypto } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { JSDOM, VirtualConsole } from "jsdom";

/** @import { Line } from "../../types.mjs" */

/**
 * Lo que la página muestra tras una comprobación.
 * @typedef {object} Shown
 * @property {string} verdict `valid` o `invalid`.
 * @property {string | null} code Código del rechazo.
 * @property {number | null} file Archivo responsable del rechazo.
 * @property {string[]} details Formato, referencia y cotejo, tal como se leen.
 * @property {string | null} comparison
 * @property {Line[]} lines Posiciones reconstruidas desde la lista.
 * @property {string} text Todo el texto del resultado.
 */

const POLL_MS = 5;
const POLL_LIMIT = 2000;
/** Vueltas del bucle de eventos que se espera, como mucho, a que una página quede en reposo. */
const IDLE_LIMIT = 100_000;

/**
 * Trabajo que cada página abierta tiene en curso fuera de su propio guion: operaciones de
 * WebCrypto y lecturas de archivo. Es todo aquello por lo que espera una comprobación; lo demás
 * son continuaciones suyas, que se agotan antes de la siguiente vuelta del bucle de eventos.
 * También cuántos archivos ha llegado a leer.
 * @type {WeakMap<object, { pending: number, reads: number }>}
 */
const work = new WeakMap();

/**
 * Anota que la página espera por esa operación hasta que termine, bien o mal.
 * @template T
 * @param {object} window
 * @param {Promise<T>} operation
 * @returns {Promise<T>}
 */
function tracked(window, operation) {
  const own = work.get(window);
  assert.ok(own, "La página no se abrió con este arnés");
  const finished = () => {
    own.pending -= 1;
  };
  own.pending += 1;
  operation.then(finished, finished);
  return operation;
}

/**
 * El WebCrypto de Node, anotando cada operación que la página le pide.
 * @param {object} window
 * @returns {typeof webcrypto.subtle}
 */
const trackedCrypto = (window) =>
  new Proxy(webcrypto.subtle, {
    get(subtle, name) {
      const member = Reflect.get(subtle, name);
      if (typeof member !== "function") return member;
      return (/** @type {unknown[]} */ ...args) =>
        tracked(window, Reflect.apply(member, subtle, args));
    },
  });
export const SLOTS = /** @type {const} */ (["initial", "request", "grant"]);

/**
 * Lo que la página necesita del navegador y un navegador antiguo puede no traer.
 * `TextDecoder` lo usan las bibliotecas nada más cargarse: sin él el guion no llega a arrancar.
 * @typedef {"crypto" | "subtle" | "isWellFormed" | "arrayBuffer" | "TextDecoder"} Capability
 */

/**
 * Cómo se abre la página.
 * @typedef {object} Browser
 * @property {Capability} [lacks] Lo que al navegador le falta. jsdom no trae `crypto.subtle`:
 *   se le presta el de Node salvo que sea eso lo que falta.
 * @property {string[]} [languages] Idiomas que prefiere el navegador, en orden.
 * @property {unknown[]} [errors] Donde anotar los errores del guion en lugar de imprimirlos.
 */

/**
 * Deja la página sin una de las cosas que necesita.
 * @param {Window & typeof globalThis} page
 * @param {Capability | undefined} lacks
 */
function withhold(page, lacks) {
  if (lacks !== "subtle")
    Object.defineProperty(page.crypto, "subtle", {
      value: trackedCrypto(page),
    });
  if (lacks === "crypto")
    Object.defineProperty(page, "crypto", { value: undefined });
  if (lacks === "isWellFormed")
    Reflect.deleteProperty(page.String.prototype, "isWellFormed");
  if (lacks === "arrayBuffer")
    Reflect.deleteProperty(page.Blob.prototype, "arrayBuffer");
  if (lacks === "TextDecoder") Reflect.deleteProperty(page, "TextDecoder");
}

/**
 * Abre la página y ejecuta su guion. Por defecto, en un navegador en castellano.
 * @param {string} html
 * @param {Browser} [browser]
 * @returns {Window & typeof globalThis}
 */
export function openPage(html, { lacks, languages = ["es-ES"], errors } = {}) {
  const virtualConsole = new VirtualConsole();
  if (errors) virtualConsole.on("jsdomError", (error) => errors.push(error));
  else virtualConsole.forwardTo(console);
  const { window } = new JSDOM(html, {
    runScripts: "dangerously",
    virtualConsole,
    beforeParse(page) {
      work.set(page, { pending: 0, reads: 0 });
      Object.defineProperty(page.navigator, "languages", { value: languages });
      withhold(page, lacks);
    },
  });
  return window;
}

/**
 * Si un elemento se ve: ni él ni lo que lo contiene está oculto por `hidden` o por una regla de
 * la hoja de la página. jsdom no maqueta, pero sí resuelve qué reglas alcanzan a un elemento.
 * @param {Window & typeof globalThis} window
 * @param {Element} element
 * @returns {boolean}
 */
export function displayed(window, element) {
  /** @type {Element | null} */
  let node = element;
  for (; node; node = node.parentElement)
    if (
      node.hasAttribute("hidden") ||
      window.getComputedStyle(node).display === "none"
    )
      return false;
  return true;
}

/**
 * Archivos que la página ha llegado a leer desde que se abrió.
 * @param {Window & typeof globalThis} window
 */
export const reads = (window) => work.get(window)?.reads;

/**
 * Abre la página como un navegador sin JavaScript: no ejecuta el guion y `noscript` se ve.
 * @param {string} html
 * @returns {Window & typeof globalThis}
 */
export const openWithoutScript = (html) => new JSDOM(html).window;

/**
 * Espera a que la página quede en reposo: sin ninguna operación de WebCrypto ni lectura de
 * archivo en curso al empezar una vuelta del bucle de eventos. Una comprobación pedida antes ha
 * terminado entonces del todo, se haya pintado su veredicto o se haya descartado. No depende del
 * reloj: sirve para afirmar que una comprobación descartada no llega a pintarse.
 * @param {Window & typeof globalThis} window
 */
export async function idle(window) {
  const own = work.get(window);
  assert.ok(own, "La página no se abrió con este arnés");
  for (let turns = 0; turns < IDLE_LIMIT; turns++) {
    await new Promise((resolve) => setImmediate(resolve));
    if (own.pending === 0) return;
  }
  throw new Error("La página no llegó a quedar en reposo");
}

/**
 * Archivo que la página puede leer, con su lectura anotada como trabajo en curso.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {string} name
 * @param {() => Promise<ArrayBuffer>} [read] Lectura, si no es la del propio archivo.
 */
function fileOf(window, bytes, name, read) {
  const file = new window.File([bytes], name);
  const own = work.get(window);
  assert.ok(own, "La página no se abrió con este arnés");
  const content = read ?? (() => window.Blob.prototype.arrayBuffer.call(file));
  Object.defineProperty(file, "arrayBuffer", {
    value() {
      own.reads += 1;
      return tracked(window, content());
    },
  });
  return file;
}

/**
 * Pone un archivo en una casilla y avisa a la página, como al elegirlo.
 * @param {Window & typeof globalThis} window
 * @param {(typeof SLOTS)[number]} slot
 * @param {File[]} files
 */
function place(window, slot, files) {
  const input = one(window.document, `#${slot}`, window.HTMLInputElement);
  Object.defineProperty(input, "files", { value: files, configurable: true });
  input.dispatchEvent(new window.Event("change"));
}

/**
 * Elige en una casilla un archivo que el navegador no consigue leer.
 * @param {Window & typeof globalThis} window
 * @param {(typeof SLOTS)[number]} slot
 */
export const chooseUnreadable = (window, slot) =>
  place(window, slot, [
    fileOf(window, new Uint8Array(), `${slot}.slines`, () =>
      Promise.reject(new Error("RUTA_PRIVADA")),
    ),
  ]);

/**
 * Elige en una casilla un archivo que dice tener ese tamaño, sin su contenido.
 * @param {Window & typeof globalThis} window
 * @param {(typeof SLOTS)[number]} slot
 * @param {number} size
 */
export function chooseSized(window, slot, size) {
  const file = fileOf(window, new Uint8Array(), `${slot}.slines`);
  Object.defineProperty(file, "size", { value: size });
  place(window, slot, [file]);
}

/**
 * Deja una casilla sin archivo, como al cancelar el selector tras haber elegido uno.
 * @param {Window & typeof globalThis} window
 * @param {(typeof SLOTS)[number]} slot
 */
export const unchoose = (window, slot) => place(window, slot, []);

/**
 * @template {Element} T
 * @param {ParentNode} root
 * @param {string} selector
 * @param {new () => T} type
 * @returns {T}
 */
export function one(root, selector, type) {
  const element = root.querySelector(selector);
  assert.ok(element instanceof type, `Falta ${selector}`);
  return element;
}

/** @param {Window & typeof globalThis} window */
export const checkButton = (window) =>
  one(window.document, "#check", window.HTMLButtonElement);

/**
 * Posiciones que se ven en la lista: los tramos de huecos vuelven a ser posiciones privadas.
 * @param {Window & typeof globalThis} window
 * @returns {Line[]}
 */
function shownLines(window) {
  /** @type {Line[]} */
  const lines = [];
  for (const item of window.document.querySelectorAll("#result .lines li")) {
    assert.ok(item instanceof window.HTMLElement);
    const { position, from, to } = item.dataset;
    if (position === undefined) {
      for (let slot = Number(from); slot <= Number(to); slot++)
        lines.push({ kind: "private", position: slot });
      continue;
    }
    lines.push({
      kind: "revealed",
      position: Number(position),
      alias: item.querySelector(".alias")?.textContent ?? "",
      text: item.querySelector(".message")?.textContent ?? "",
    });
  }
  return lines;
}

/**
 * Lee el resultado que hay en pantalla.
 * @param {Window & typeof globalThis} window
 * @returns {Shown}
 */
export function shown(window) {
  const result = one(window.document, "#result", window.HTMLElement);
  const box = one(result, ".verdict", window.HTMLElement);
  const { verdict = "", code = null, file } = box.dataset;
  const list = result.querySelector("dl");
  return {
    verdict,
    code,
    file: file === undefined ? null : Number(file),
    details: [...result.querySelectorAll("dd")].map((dd) => dd.textContent),
    comparison:
      list instanceof window.HTMLElement
        ? (list.dataset.comparison ?? null)
        : null,
    lines: shownLines(window),
    text: result.textContent,
  };
}

/**
 * Elige un archivo en una casilla, como lo haría una persona.
 * @param {Window & typeof globalThis} window
 * @param {(typeof SLOTS)[number]} slot
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {string} [name]
 */
export const choose = (window, slot, bytes, name = `${slot}.slines`) =>
  place(window, slot, [fileOf(window, bytes, name)]);

/**
 * Suelta uno o varios archivos, con el mismo contenido, en la zona de la página.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {...string} names
 */
export function drop(window, bytes, ...names) {
  const event = new window.Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", {
    value: { files: names.map((name) => fileOf(window, bytes, name)) },
  });
  one(window.document, "#drop", window.HTMLElement).dispatchEvent(event);
}

/**
 * Abre la página, ejecuta el caso y la cierra.
 * @param {string} html
 * @param {(window: Window & typeof globalThis) => Promise<void>} scenario
 */
export async function withPage(html, scenario) {
  const window = openPage(html);
  try {
    await scenario(window);
  } finally {
    window.close();
  }
}

/**
 * Escribe la referencia recibida por otro canal.
 * @param {Window & typeof globalThis} window
 * @param {string} reference
 */
export function typeReference(window, reference) {
  const input = one(window.document, "#expected", window.HTMLInputElement);
  input.value = reference;
  input.dispatchEvent(new window.Event("input"));
}

/**
 * Pulsa un botón de la página por su identificador.
 * @param {Window & typeof globalThis} window
 * @param {"check" | "reset"} id
 */
export const press = (window, id) =>
  one(window.document, `#${id}`, window.HTMLButtonElement).click();

/**
 * Veredicto que hay en pantalla, si hay alguno.
 * @param {Window & typeof globalThis} window
 */
export const verdict = (window) =>
  window.document.querySelector("#result .verdict");

/**
 * Espera a que la página muestre un veredicto y lo lee.
 * @param {Window & typeof globalThis} window
 * @returns {Promise<Shown>}
 */
export async function settled(window) {
  for (let waited = 0; waited < POLL_LIMIT; waited += POLL_MS) {
    if (verdict(window)) return shown(window);
    await sleep(POLL_MS);
  }
  throw new Error("La página no mostró ningún veredicto");
}

/**
 * Elige los archivos, escribe la referencia si la hay, pulsa «Comprobar» y espera el veredicto.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>[]} files Inicial y, si procede, petición y ampliación.
 * @param {string | null} [expected] Referencia recibida por otro canal.
 * @returns {Promise<Shown>}
 */
export async function check(window, files, expected = null) {
  for (const [i, bytes] of files.entries()) {
    const slot = SLOTS[i];
    assert.ok(slot, "Como mucho tres archivos");
    choose(window, slot, bytes, `archivo-${i + 1}.slines`);
  }
  if (expected !== null) typeReference(window, expected);
  press(window, "check");
  return settled(window);
}

/**
 * Botón que muestra u oculta los mensajes revelados.
 * @param {Window & typeof globalThis} window
 */
export const textToggle = (window) =>
  one(window.document, "#result button", window.HTMLButtonElement);

/**
 * Pulsa el botón que muestra u oculta los mensajes revelados.
 * @param {Window & typeof globalThis} window
 */
export const showMessages = (window) => textToggle(window).click();
