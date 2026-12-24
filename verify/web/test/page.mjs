// Arnés de la página construida: la abre en jsdom, elige archivos como lo haría una persona y
// lee del DOM lo que se ve. jsdom no trae WebCrypto: se le presta el de Node, que es el mismo
// estándar que implementan los navegadores.
import assert from "node:assert/strict";
import { webcrypto } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { JSDOM } from "jsdom";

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
/**
 * Espera tras la que una comprobación ya habría pintado su veredicto: en jsdom tarda decenas de
 * milisegundos. Sirve para afirmar que una comprobación descartada no llega a pintarse.
 */
const QUIET_MS = 400;
export const SLOTS = /** @type {const} */ (["initial", "request", "grant"]);

/**
 * Cómo se abre la página.
 * @typedef {object} Browser
 * @property {boolean} [crypto] `false` la deja sin WebCrypto, como un navegador antiguo.
 * @property {string[]} [languages] Idiomas que prefiere el navegador, en orden.
 */

/**
 * Abre la página y ejecuta su guion. Por defecto, en un navegador en castellano.
 * @param {string} html
 * @param {Browser} [browser]
 * @returns {Window & typeof globalThis}
 */
export function openPage(html, { crypto = true, languages = ["es-ES"] } = {}) {
  const { window } = new JSDOM(html, {
    runScripts: "dangerously",
    beforeParse(page) {
      Object.defineProperty(page.navigator, "languages", { value: languages });
      if (!crypto) return;
      Object.defineProperty(page.crypto, "subtle", {
        value: webcrypto.subtle,
      });
    },
  });
  return window;
}

/**
 * Abre la página como un navegador sin JavaScript: no ejecuta el guion y `noscript` se ve.
 * @param {string} html
 * @returns {Window & typeof globalThis}
 */
export const openWithoutScript = (html) => new JSDOM(html).window;

/** Deja pasar el tiempo en el que una comprobación en curso habría terminado. */
export const quiet = () => sleep(QUIET_MS);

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
export function choose(window, slot, bytes, name = `${slot}.slines`) {
  const input = one(window.document, `#${slot}`, window.HTMLInputElement);
  Object.defineProperty(input, "files", {
    value: [new window.File([bytes], name)],
    configurable: true,
  });
  input.dispatchEvent(new window.Event("change"));
}

/**
 * Suelta uno o varios archivos, con el mismo contenido, en la zona de la página.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>} bytes
 * @param {...string} names
 */
export function drop(window, bytes, ...names) {
  const event = new window.Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", {
    value: { files: names.map((name) => new window.File([bytes], name)) },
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
