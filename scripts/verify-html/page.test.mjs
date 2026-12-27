// Montaje de la página con una plantilla mínima: lo que se incrusta, cómo se escapa, qué se
// rechaza y a qué resúmenes queda ligada la política. Lo esperado va escrito o se calcula aquí
// con `node:crypto`, nunca con la función que se prueba.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import {
  assemblePage,
  contentPolicy,
  inlineContent,
  languageNotes,
} from "./page.mjs";

/**
 * Resumen de un elemento en línea como lo escribe una política de contenido.
 * @param {string} content
 */
const sourceHash = (content) =>
  `'sha256-${createHash("sha256").update(content, "utf8").digest("base64")}'`;

/**
 * Las siete directivas, escritas, para un estilo y un guion.
 * @param {string} style
 * @param {string} script
 */
const policyFor = (style, script) =>
  `default-src 'none'; script-src ${sourceHash(script)}; style-src ${sourceHash(style)}; connect-src 'none'; img-src 'none'; form-action 'none'; base-uri 'none'`;

/** Plantilla con los cinco huecos, cada uno una vez. */
const TEMPLATE = [
  '<meta http-equiv="Content-Security-Policy" content="%CSP%" />',
  "<style>%STYLE%</style>",
  "<noscript>%NOSCRIPT%</noscript>",
  "<script>%SCRIPT%</script>",
  '<div id="cannot-run">%CANNOT_RUN%</div>',
  "",
].join("\n");

const PARTS = {
  css: "p { color: red }",
  code: "run();",
  noscript: "<p>sin guion</p>",
  cannotRun: "<p>no arranca</p>",
};
const NOT_EMBEDDABLE = {
  message: "El guion o el estilo no se pueden incrustar tal cual",
};

test("política: las siete directivas, con el resumen SHA-256 en base64 del texto exacto de cada elemento", () => {
  // Resúmenes conocidos del texto vacío y de «abc», escritos: no salen de ninguna función.
  assert.equal(
    contentPolicy("", "abc"),
    "default-src 'none'; script-src 'sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0='; style-src 'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='; connect-src 'none'; img-src 'none'; form-action 'none'; base-uri 'none'",
  );
  // El estilo y el guion no se confunden, y un blanco de más cambia el resumen.
  assert.equal(contentPolicy("s", "g"), policyFor("s", "g"));
  assert.notEqual(contentPolicy("s", "g"), contentPolicy("g", "s"));
  assert.notEqual(contentPolicy("s", "g"), contentPolicy("s", "g "));
  assert.notEqual(contentPolicy("s", "g"), contentPolicy(" s", "g"));
});

test("contenido en línea: lo que hay entre las etiquetas, tal cual, y un error si falta alguno", () => {
  assert.deepEqual(
    inlineContent("<style>\n a{} \n</style><p></p><script> f()\n</script>"),
    { style: "\n a{} \n", script: " f()\n" },
  );
  // Vacíos existen; lo que hay hasta la primera etiqueta de cierre, y no más.
  assert.deepEqual(
    inlineContent("<script></script><style></style></style></script>"),
    { style: "", script: "" },
  );
  const missing = {
    message: "La página debe tener un estilo y un guion en línea",
  };
  assert.throws(() => inlineContent("<style>a{}</style>"), missing);
  assert.throws(() => inlineContent("<script>f()</script>"), missing);
  assert.throws(() => inlineContent(""), missing);
});

test("avisos: un párrafo por idioma, con el código y el texto escapados", () => {
  assert.equal(languageNotes([]), "");
  assert.equal(languageNotes([["es", "Hola"]]), '<p lang="es">Hola</p>');
  assert.equal(
    languageNotes([
      ["es", 'a & b < c > d "e" &amp; <b>'],
      ['x"><i>&', "t"],
    ]),
    '<p lang="es">a &amp; b &lt; c &gt; d &quot;e&quot; &amp;amp; &lt;b&gt;</p>\n      <p lang="x&quot;&gt;&lt;i&gt;&amp;">t</p>',
  );
});

test("montaje: cada parte va en su hueco y la política queda ligada a lo que se incrustó", () => {
  assert.equal(
    assemblePage(TEMPLATE, PARTS),
    [
      `<meta http-equiv="Content-Security-Policy" content="${policyFor("p { color: red }", "run();")}" />`,
      "<style>p { color: red }</style>",
      "<noscript><p>sin guion</p></noscript>",
      "<script>run();</script>",
      '<div id="cannot-run"><p>no arranca</p></div>',
      "",
    ].join("\n"),
  );
  // El resumen es el de lo que queda entre las etiquetas, con los blancos de la plantilla.
  const spaced =
    "%CSP%|<style>\n  %STYLE%\n</style><script>\n%SCRIPT% </script>";
  assert.equal(
    assemblePage(spaced, { ...PARTS, noscript: "", cannotRun: "" }),
    `${policyFor("\n  p { color: red }\n", "\nrun(); ")}|<style>\n  p { color: red }\n</style><script>\nrun(); </script>`,
  );
});

test("montaje: el guion y el estilo se recortan, y los finales de línea de Windows se escriben como `\\n`", () => {
  const windows = TEMPLATE.replaceAll("\n", "\r\n");
  const page = assemblePage(windows, {
    ...PARTS,
    css: "\r\n  a { }\r\n  b { }\r\n\r\n",
    code: "\n  run();\n\n",
  });
  assert.equal(
    page,
    assemblePage(TEMPLATE, { ...PARTS, css: "a { }\n  b { }" }),
  );
  assert.ok(!page.includes("\r"));
  assert.match(page, /<style>a \{ \}\n {2}b \{ \}<\/style>/);
  assert.match(page, /<script>run\(\);<\/script>/);
});

test("montaje: un cierre de guion escrito en el guion se neutraliza, en cualquier caja y todas las veces", () => {
  const page = assemblePage(TEMPLATE, {
    ...PARTS,
    code: 'a("</script>"); b("</SCRIPT >"); c("</ScRiPt>");',
  });
  const script = 'a("<\\/script>"); b("<\\/script >"); c("<\\/script>");';
  assert.equal(inlineContent(page).script, script);
  assert.ok(page.includes(`script-src ${sourceHash(script)};`));
  assert.equal(page.match(/<\/script>/g)?.length, 1);
});

test("montaje: lo que cambiaría de elemento, o lo que el navegador normaliza al leer, no se incrusta", () => {
  /** @param {Partial<typeof PARTS>} parts */
  const assembling = (parts) => () =>
    assemblePage(TEMPLATE, { ...PARTS, ...parts });
  for (const code of [
    "a <!-- b",
    'a("<script>")',
    'a("<SCRIPT src=x>")',
    "a\rb",
    "a\r\nb",
    "a\0b",
  ])
    assert.throws(assembling({ code }), NOT_EMBEDDABLE, JSON.stringify(code));
  for (const css of [
    "a { } </style>",
    "a { } </STYLE >",
    "a { } <!-- b",
    "a { }\rb { }",
    "a { }\0",
  ])
    assert.throws(assembling({ css }), NOT_EMBEDDABLE, JSON.stringify(css));
  // Cada regla es de su elemento: lo que cierra un estilo es texto corriente en un guion, y
  // lo que abre un guion, en un estilo. Un cierre de guion en el estilo tampoco lo cierra.
  const crossed = assemblePage(TEMPLATE, {
    ...PARTS,
    code: 'a("</style>")',
    css: 'a::after { content: "<script" }',
  });
  assert.deepEqual(inlineContent(crossed), {
    style: 'a::after { content: "<script" }',
    script: 'a("</style>")',
  });
  // Un retorno de carro al final se recorta antes de mirar nada: no llega a la página.
  assert.equal(
    assemblePage(TEMPLATE, { ...PARTS, code: "run();\r\n", css: "a { }\r" }),
    assemblePage(TEMPLATE, { ...PARTS, css: "a { }" }),
  );
});

test("montaje: lo incrustado es texto: ni patrones de sustitución ni huecos escritos dentro de una parte", () => {
  const patterns = "$& $1 $$ $` $'";
  const withPatterns = assemblePage(TEMPLATE, {
    css: `a::after { content: "${patterns}" }`,
    code: `a("${patterns}");`,
    noscript: patterns,
    cannotRun: patterns,
  });
  assert.deepEqual(inlineContent(withPatterns), {
    style: `a::after { content: "${patterns}" }`,
    script: `a("${patterns}");`,
  });
  assert.ok(withPatterns.includes(`<noscript>${patterns}</noscript>`));
  assert.ok(withPatterns.includes(`<div id="cannot-run">${patterns}</div>`));
  // Un hueco escrito dentro de una parte se queda como está, vaya antes o después del suyo.
  const slots = "%CSP% %STYLE% %NOSCRIPT% %SCRIPT% %CANNOT_RUN%";
  const withSlots = assemblePage(TEMPLATE, {
    css: `a::after { content: "${slots}" }`,
    code: `a("${slots}");`,
    noscript: slots,
    cannotRun: slots,
  });
  assert.equal(
    withSlots,
    [
      `<meta http-equiv="Content-Security-Policy" content="${policyFor(`a::after { content: "${slots}" }`, `a("${slots}");`)}" />`,
      `<style>a::after { content: "${slots}" }</style>`,
      `<noscript>${slots}</noscript>`,
      `<script>a("${slots}");</script>`,
      `<div id="cannot-run">${slots}</div>`,
      "",
    ].join("\n"),
  );
});

test("montaje: la plantilla lleva un único hueco para la política, y un estilo y un guion en línea", () => {
  const single = {
    message: "La plantilla debe tener un único hueco para la política",
  };
  assert.throws(
    () => assemblePage(TEMPLATE.replace("%CSP%", ""), PARTS),
    single,
  );
  assert.throws(() => assemblePage(`${TEMPLATE}%CSP%`, PARTS), single);
  assert.throws(() => assemblePage("%CSP%<style>%STYLE%</style>", PARTS), {
    message: "La página debe tener un estilo y un guion en línea",
  });
  // El hueco puede ser lo primero o lo último de la plantilla.
  assert.equal(
    assemblePage("%CSP%<style></style><script></script>", PARTS),
    `${policyFor("", "")}<style></style><script></script>`,
  );
  assert.equal(
    assemblePage("<style></style><script></script>%CSP%", PARTS),
    `<style></style><script></script>${policyFor("", "")}`,
  );
});
