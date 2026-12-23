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
const SLOTS = ["initial", "request", "grant"];

/**
 * Abre la página y ejecuta su guion.
 * @param {string} html
 * @param {boolean} [withCrypto] `false` deja la página sin WebCrypto, como un navegador antiguo.
 * @returns {Window & typeof globalThis}
 */
export function openPage(html, withCrypto = true) {
  const { window } = new JSDOM(html, {
    runScripts: "dangerously",
    beforeParse(page) {
      if (!withCrypto) return;
      Object.defineProperty(page.crypto, "subtle", {
        value: webcrypto.subtle,
      });
    },
  });
  return window;
}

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
 * Elige los archivos, escribe la referencia si la hay, pulsa «Comprobar» y espera el veredicto.
 * @param {Window & typeof globalThis} window
 * @param {Uint8Array<ArrayBuffer>[]} files Inicial y, si procede, petición y ampliación.
 * @param {string | null} [expected] Referencia recibida por otro canal.
 * @returns {Promise<Shown>}
 */
export async function check(window, files, expected = null) {
  const { document } = window;
  for (const [i, bytes] of files.entries()) {
    const input = one(document, `#${SLOTS[i]}`, window.HTMLInputElement);
    const file = new window.File([bytes], `archivo-${i + 1}.slines`);
    Object.defineProperty(input, "files", {
      value: [file],
      configurable: true,
    });
    input.dispatchEvent(new window.Event("change"));
  }
  if (expected !== null)
    one(document, "#expected", window.HTMLInputElement).value = expected;
  one(document, "#check", window.HTMLButtonElement).click();
  for (let waited = 0; waited < POLL_LIMIT; waited += POLL_MS) {
    if (document.querySelector("#result .verdict")) return shown(window);
    await sleep(POLL_MS);
  }
  throw new Error("La página no mostró ningún veredicto");
}

/**
 * Pulsa el botón que muestra los mensajes revelados.
 * @param {Window & typeof globalThis} window
 * @param {string} [within] Selector del contenedor del resultado.
 */
export const showMessages = (window, within = "#result") =>
  one(window.document, `${within} button`, window.HTMLButtonElement).click();
