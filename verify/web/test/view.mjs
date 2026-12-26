// Vistas del resultado, pintadas en un documento vacío: lo que escriben, entero. No necesitan la
// página construida ni un núcleo: reciben un resultado y devuelven elementos.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CODES, isVerdict } from "../../errors.mjs";
import { builder } from "../dom.mjs";
import { TEXTS } from "../texts.mjs";
import { failureView, grouped, resultView } from "../view.mjs";
import { one, openWithoutScript } from "./page.mjs";

/**
 * @import { ErrorCode, FileIndex } from "../../errors.mjs"
 * @import { ChainResult, Line } from "../../types.mjs"
 */

const es = TEXTS.es;

/**
 * Marcado de unas vistas pintadas en un documento vacío.
 * @param {(make: ReturnType<typeof builder>) => HTMLElement[]} view
 * @returns {string[]} El de cada elemento de primer nivel.
 */
function painted(view) {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    return view(builder(window.document)).map((element) => element.outerHTML);
  } finally {
    window.close();
  }
}

/** @type {Line[]} */
const LINES = [
  { kind: "private", position: 1 },
  { kind: "private", position: 2 },
  { kind: "revealed", position: 3, alias: "A", text: "Hola\u202e" },
  { kind: "private", position: 4 },
  { kind: "revealed", position: 5, alias: "B", text: "Adiós" },
];
/** @type {ChainResult} */
const RESULT = {
  format: 1,
  receipt_id: "referencia",
  comparison: "pending",
  lines: LINES,
};
const VERDICT = `<div class="verdict valid" data-verdict="valid"><h3 class="verdict-title" tabindex="-1">Válido</h3><p>${es.validText}</p></div>`;
const NOTICES = `<section class="notices"><h3>Qué significa y qué no</h3><p>${es.scope}</p><p>${es.gaps}</p></section>`;
const SIGNER = `<h3>Quién firma</h3><p>${es.signerText}</p>`;
const DETAILS = `<section><h3>Datos del recibo</h3><dl data-comparison="pending"><dt>Formato</dt><dd>1</dd><dt>Referencia del recibo</dt><dd>referencia</dd><dt>Cotejo de la referencia</dt><dd>${es.comparisonPending}</dd></dl>${SIGNER}</section>`;

test("vista: un resultado válido se pinta entero, con cada mensaje pedido y cada tramo de huecos", () => {
  const view = painted((make) =>
    resultView(make, es, RESULT, { shown: true, toggle() {} }),
  );
  assert.deepEqual(view, [
    VERDICT,
    NOTICES,
    "<section><h3>Mensajes y huecos</h3><p>Se revelan 2 mensajes. 3 posiciones no se revelan.</p>" +
      '<button class="secondary" type="button" aria-expanded="true">Ocultar los mensajes revelados</button>' +
      '<ol class="lines">' +
      '<li class="gap" data-from="1" data-to="2">Posiciones 1 a 2: no reveladas</li>' +
      '<li data-position="3"><span class="position">Posición 3 · Mensaje revelado</span><span class="alias">A</span>' +
      '<p class="message">Hola<bdi class="marked-code" dir="ltr">U+202E</bdi></p></li>' +
      '<li class="gap" data-from="4" data-to="4">Posición 4: no revelada</li>' +
      '<li data-position="5"><span class="position">Posición 5 · Mensaje revelado</span><span class="alias">B</span>' +
      '<p class="message">Adiós</p></li>' +
      "</ol></section>",
    DETAILS,
  ]);
});

test("vista: sin pedirlo, los mensajes revelados no llevan alias ni texto", () => {
  const [, , messages] = painted((make) =>
    resultView(make, es, RESULT, { shown: false, toggle() {} }),
  );
  assert.equal(
    messages,
    "<section><h3>Mensajes y huecos</h3><p>Se revelan 2 mensajes. 3 posiciones no se revelan.</p>" +
      '<button class="secondary" type="button" aria-expanded="false">Mostrar los mensajes revelados</button>' +
      '<ol class="lines">' +
      '<li class="gap" data-from="1" data-to="2">Posiciones 1 a 2: no reveladas</li>' +
      '<li data-position="3"><span class="position">Posición 3 · Mensaje revelado (texto oculto)</span></li>' +
      '<li class="gap" data-from="4" data-to="4">Posición 4: no revelada</li>' +
      '<li data-position="5"><span class="position">Posición 5 · Mensaje revelado (texto oculto)</span></li>' +
      "</ol></section>",
  );
});

test("vista: el formato 2 añade su aviso, el cotejo dice si coincide y la referencia se pinta con sus códigos", () => {
  /** @type {ChainResult} */
  const result = {
    format: 2,
    receipt_id: "ref\u200berencia",
    comparison: "matched",
    lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
  };
  const [, notices, messages, details] = painted((make) =>
    resultView(make, es, result, { shown: false, toggle() {} }),
  );
  assert.equal(
    notices,
    `<section class="notices"><h3>Qué significa y qué no</h3><p>${es.scope}</p><p>${es.gaps}</p><p>${es.padding}</p></section>`,
  );
  // Un solo mensaje y ninguna posición sin revelar: singular y cero.
  assert.match(
    messages ?? "",
    /<p>Se revela 1 mensaje\. 0 posiciones no se revelan\.<\/p>/,
  );
  assert.equal(
    details,
    `<section><h3>Datos del recibo</h3><dl data-comparison="matched"><dt>Formato</dt><dd>2</dd><dt>Referencia del recibo</dt><dd>ref<bdi class="marked-code" dir="ltr">U+200B</bdi>erencia</dd><dt>Cotejo de la referencia</dt><dd>${es.comparisonMatch}</dd></dl>${SIGNER}</section>`,
  );
});

test("vista: sin mensajes revelados no hay nada que mostrar, y el botón no se ofrece", () => {
  /** @type {ChainResult} */
  const result = { ...RESULT, lines: [{ kind: "private", position: 1 }] };
  const [, , messages] = painted((make) =>
    resultView(make, es, result, { shown: false, toggle() {} }),
  );
  assert.equal(
    messages,
    "<section><h3>Mensajes y huecos</h3><p>Se revelan 0 mensajes. 1 posición no se revela.</p>" +
      '<button class="secondary" type="button" hidden="" aria-expanded="false">Mostrar los mensajes revelados</button>' +
      '<ol class="lines"><li class="gap" data-from="1" data-to="1">Posición 1: no revelada</li></ol></section>',
  );
});

test("vista: las posiciones privadas consecutivas se unen en tramos, sin cambiar las líneas recibidas", () => {
  const before = structuredClone(LINES);
  assert.deepEqual(grouped(LINES), [
    { kind: "gap", from: 1, to: 2 },
    LINES[2],
    { kind: "gap", from: 4, to: 4 },
    LINES[4],
  ]);
  assert.deepEqual(LINES, before);
  assert.deepEqual(grouped([]), []);
  const long = Array.from({ length: 256 }, (_, i) => ({
    kind: /** @type {const} */ ("private"),
    position: i + 1,
  }));
  assert.deepEqual(grouped(long), [{ kind: "gap", from: 1, to: 256 }]);
});

test("vista: un rechazo se pinta con su texto, su código y el archivo responsable, y nada más", () => {
  /**
   * @param {ErrorCode} code
   * @param {FileIndex | null} file
   */
  const failure = (code, file) =>
    painted((make) => failureView(make, es, code, file));
  assert.deepEqual(failure("E_CHAIN", 3), [
    '<div class="verdict invalid" data-verdict="invalid" role="alert" data-code="E_CHAIN" data-file="3">' +
      `<h3 class="verdict-title" tabindex="-1">No válido</h3><p>${es.invalidText}</p>` +
      `<p>${es.errors.E_CHAIN}</p>` +
      '<p class="code">Código: E_CHAIN · Archivo: la ampliación</p>' +
      "<p>No se muestra contenido.</p></div>",
  ]);
  assert.match(
    failure("E_JSON", 1)[0] ?? "",
    / · Archivo: el archivo recibido</,
  );
  assert.match(failure("E_KIND", 2)[0] ?? "", / · Archivo: la petición</);
  // Sin archivo responsable no se nombra ninguno, y lo que no es un veredicto no dice «No válido».
  assert.deepEqual(failure("E_USAGE", null), [
    '<div class="verdict invalid" data-verdict="invalid" role="alert" data-code="E_USAGE">' +
      `<h3 class="verdict-title" tabindex="-1">No se pudo comprobar</h3><p>${es.failedText}</p>` +
      `<p>${es.errors.E_USAGE}</p>` +
      '<p class="code">Código: E_USAGE</p>' +
      "<p>No se muestra contenido.</p></div>",
  ]);
});

test("vista: cada clase que pinta tiene su regla en el estilo de la página", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\{[^}]*\}/g, " ");
  const styled = new Set(
    [...css.matchAll(/\.([a-z][\w-]*)/g)].map(([, name]) => name),
  );
  const markup = [
    ...painted((make) =>
      resultView(make, es, RESULT, { shown: true, toggle() {} }),
    ),
    ...painted((make) => failureView(make, es, "E_CHAIN", 3)),
  ].join("");
  const used = new Set(
    [...markup.matchAll(/class="([^"]*)"/g)].flatMap(([, names = ""]) =>
      names.split(" "),
    ),
  );
  assert.ok(used.size >= 10);
  assert.deepEqual(
    [...used].filter((name) => !styled.has(name)),
    [],
  );
});

test("vista: el contenido de un recibo se pinta como texto y con los controles a la vista", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const hostile = '<img src=x onerror="alert(1)">\u202e\u0007\nfin';
    /** @type {ChainResult} */
    const result = {
      format: 1,
      receipt_id: "<b>referencia</b>",
      comparison: "pending",
      lines: [
        { kind: "private", position: 1 },
        { kind: "revealed", position: 2, alias: "<i>A</i>", text: hostile },
      ],
    };
    const make = builder(window.document);
    const text = { shown: true, toggle() {} };
    window.document.body.append(...resultView(make, TEXTS.es, result, text));
    assert.equal(window.document.querySelector("img, b, i, script"), null);
    assert.equal(
      window.document.querySelector(".message")?.textContent,
      '<img src=x onerror="alert(1)">U+202EU+0007\nfin',
    );
    assert.equal(
      window.document.querySelector(".alias")?.textContent,
      "<i>A</i>",
    );
  } finally {
    window.close();
  }
});

test("vista: la vista pinta lo que recibe; mostrar u ocultar no es estado suyo", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const { document } = window;
    /** @type {ChainResult} */
    const result = {
      format: 1,
      receipt_id: "referencia",
      comparison: "pending",
      lines: [{ kind: "revealed", position: 1, alias: "A", text: "Hola" }],
    };
    let asked = 0;
    for (const shown of [false, true]) {
      const text = { shown, toggle: () => (asked += 1) };
      document.body.replaceChildren(
        ...resultView(builder(document), TEXTS.es, result, text),
      );
      const toggle = one(document, "button", window.HTMLButtonElement);
      assert.equal(toggle.getAttribute("aria-expanded"), String(shown));
      assert.equal(
        toggle.textContent,
        shown ? TEXTS.es.hideText : TEXTS.es.showText,
      );
      assert.equal(document.querySelector(".message") !== null, shown);
      // Pulsar solo avisa: lo que se ve no cambia hasta que se vuelva a pintar.
      toggle.click();
      assert.equal(document.querySelector(".message") !== null, shown);
    }
    assert.equal(asked, 2);
  } finally {
    window.close();
  }
});

test("vista: «No válido» solo para un veredicto; lo demás es una comprobación que no se hizo", () => {
  const window = openWithoutScript("<!doctype html><title>vacía</title>");
  try {
    const make = builder(window.document);
    const texts = TEXTS.es;
    /** @param {ErrorCode} code */
    const title = (code) =>
      failureView(make, texts, code, null)[0]?.querySelector("h3")?.textContent;
    assert.deepEqual(
      CODES.filter((code) => !isVerdict(code)),
      [
        "E_USAGE",
        "E_READ",
        "E_SCHEMAS_UNAVAILABLE",
        "E_DEPENDENCIES",
        "E_INTERNAL",
      ],
    );
    for (const code of CODES)
      assert.equal(
        title(code),
        isVerdict(code) ? texts.invalidTitle : texts.failedTitle,
        code,
      );
    assert.equal(title("E_SCHEMAS_UNAVAILABLE"), "No se pudo comprobar");
    assert.equal(title("E_OUTER_SIGNATURE"), "No válido");
  } finally {
    window.close();
  }
});
