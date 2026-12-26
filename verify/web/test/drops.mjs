// Archivos soltados en la página: dónde se admiten, y qué pasa cuando llegan varios a la vez.
import assert from "node:assert/strict";
import { test } from "node:test";
import { example, html } from "./built.mjs";
import {
  check,
  choose,
  drop,
  one,
  openPage,
  press,
  verdict,
  withPage,
} from "./page.mjs";

/** @param {(window: Window & typeof globalThis) => Promise<void>} scenario */
const onPage = (scenario) => withPage(html, scenario);
/** @param {Window & typeof globalThis} window */
const checkButton = (window) =>
  one(window.document, "#check", window.HTMLButtonElement);

/**
 * Suelta algo sobre un elemento y dice si la página ha impedido lo que el navegador haría con
 * ello por sí mismo.
 * @param {Window & typeof globalThis} window
 * @param {string} selector
 * @param {"Files" | "text/plain"} type Lo que se arrastra: un archivo o texto.
 * @returns {boolean}
 */
function dropPrevented(window, selector, type) {
  const prevented = ["dragover", "drop"].map((name) => {
    const event = new window.Event(name, { bubbles: true, cancelable: true });
    const files = type === "Files" ? [new window.File(["x"], "x.slines")] : [];
    Object.defineProperty(event, "dataTransfer", {
      value: { files, types: [type] },
    });
    one(window.document, selector, window.HTMLElement).dispatchEvent(event);
    return event.defaultPrevented;
  });
  assert.equal(prevented[0], prevented[1], selector);
  return prevented[1] ?? false;
}

test("página: un archivo soltado fuera de las casillas no sustituye la página; en una casilla, la casilla lo recibe", () =>
  onPage((window) => {
    // Fuera de un control, el navegador abriría el archivo en lugar de la página.
    for (const selector of ["body", "h1", "#result", "#check"])
      assert.equal(dropPrevented(window, selector, "Files"), true, selector);
    // La zona elige el archivo ella misma, también sobre su casilla.
    for (const selector of ["#drop", "#initial"])
      assert.equal(dropPrevented(window, selector, "Files"), true, selector);
    // Las casillas de petición y ampliación reciben el archivo como cualquier casilla.
    for (const selector of ["#request", "#grant"])
      assert.equal(dropPrevented(window, selector, "Files"), false, selector);
    // La referencia admite texto arrastrado, pero un archivo ahí también abriría el archivo.
    assert.equal(dropPrevented(window, "#expected", "text/plain"), false);
    assert.equal(dropPrevented(window, "#expected", "Files"), true);
    assert.equal(dropPrevented(window, "body", "text/plain"), true);
    return Promise.resolve();
  }));

test("página: el nombre del archivo elegido se escribe con el código de cada carácter señalado", async () => {
  const initial = await example("interop/01-inicial");
  await onPage(async (window) => {
    // Un nombre que invertiría la lectura de su extensión: «slines.exe» leído como «exe.senils».
    choose(window, "initial", initial, "recibo\u202esenils.exe");
    assert.equal(
      window.document.querySelector("#chosen")?.textContent,
      "Archivo elegido: reciboU+202Esenils.exe",
    );
  });
});

test("página: al soltar varios archivos toma el primero y dice que los demás no se han leído", async () => {
  const initial = await example("interop/01-inicial");
  /** @param {Window & typeof globalThis} window */
  const chosen = (window) =>
    window.document.querySelector("#chosen")?.textContent;
  const several =
    "Archivo elegido: uno.slines. Soltaste varios archivos: solo se ha tomado este y los demás no se han leído.";
  await onPage(async (window) => {
    drop(window, initial, "uno.slines", "dos.slines", "tres.slines");
    assert.equal(chosen(window), several);
    assert.equal(checkButton(window).disabled, false);
    // Un solo archivo soltado después ya no viene con otros: el aviso desaparece.
    drop(window, initial, "solo.slines");
    assert.equal(chosen(window), "Archivo elegido: solo.slines");
    // Elegir el inicial con su casilla también lo retira.
    drop(window, initial, "uno.slines", "dos.slines");
    assert.equal(chosen(window), several);
    choose(window, "initial", initial, "elegido.slines");
    assert.equal(chosen(window), "Archivo elegido: elegido.slines");
    // Y empezar de nuevo, con lo que una elección posterior no lo arrastra.
    drop(window, initial, "uno.slines", "dos.slines");
    press(window, "reset");
    assert.equal(chosen(window), "");
    choose(window, "initial", initial, "elegido.slines");
    assert.equal(chosen(window), "Archivo elegido: elegido.slines");
  });
  // Elegir la petición o la ampliación no cambia de qué archivo inicial habla el aviso.
  await onPage(async (window) => {
    drop(window, initial, "uno.slines", "dos.slines");
    choose(window, "request", initial);
    assert.equal(chosen(window), several);
  });
});

test("página: soltar en la zona algo que no trae archivos no cambia la entrada ni su veredicto", async () => {
  const initial = await example("interop/01-inicial");
  /** @type {unknown[]} */
  const errors = [];
  const window = openPage(html, { errors });
  try {
    const zone = one(window.document, "#drop", window.HTMLElement);
    assert.equal((await check(window, [initial])).verdict, "valid");
    // Texto arrastrado: el suceso trae una lista de archivos vacía, o no trae ninguna.
    drop(window, initial);
    zone.dispatchEvent(new window.Event("drop", { bubbles: true }));
    assert.deepEqual(errors, []);
    assert.equal(verdict(window)?.getAttribute("data-verdict"), "valid");
    assert.equal(
      window.document.querySelector("#chosen")?.textContent,
      "Archivo elegido: archivo-1.slines",
    );
  } finally {
    window.close();
  }
});
