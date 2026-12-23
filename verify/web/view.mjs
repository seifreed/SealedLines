// Vistas del resultado: veredicto, datos del recibo, mensajes, huecos y avisos.
import { safeText } from "./dom.mjs";
import { fill } from "./texts.mjs";

/**
 * @import { ErrorCode } from "../errors.mjs"
 * @import { ChainResult, Line, RevealedLine } from "../types.mjs"
 * @import { Make } from "./dom.mjs"
 * @import { Texts } from "./texts.mjs"
 */

/**
 * Tramo de posiciones consecutivas que no se revelan.
 * @typedef {{ kind: "gap", from: number, to: number }} Gap
 */

/** Fallos que no dicen nada del recibo: la comprobación no llegó a hacerse. */
const NOT_A_VERDICT = ["E_READ", "E_USAGE", "E_INTERNAL", "E_DEPENDENCIES"];

/**
 * Une las posiciones privadas consecutivas en tramos: un recibo puede tener 256 posiciones.
 * @param {Line[]} lines
 * @returns {(RevealedLine | Gap)[]}
 */
export function grouped(lines) {
  /** @type {(RevealedLine | Gap)[]} */
  const groups = [];
  for (const line of lines) {
    const last = groups.at(-1);
    if (line.kind === "revealed") groups.push(line);
    else if (last?.kind === "gap") last.to = line.position;
    else groups.push({ kind: "gap", from: line.position, to: line.position });
  }
  return groups;
}

/**
 * @param {number} count
 * @param {string} one
 * @param {string} many
 */
const counted = (count, one, many) =>
  count === 1 ? one : fill(many, { n: count });

/**
 * Cabecera del veredicto. Es lo primero que se lee y recibe el foco.
 * @param {Make} make
 * @param {"valid" | "invalid"} kind
 * @param {string} title
 * @param {string} text
 */
function verdict(make, kind, title, text) {
  const heading = make("h3", "verdict-title", title);
  heading.tabIndex = -1;
  const box = make("div", `verdict ${kind}`, "", [
    heading,
    make("p", "", text),
  ]);
  box.dataset.verdict = kind;
  return box;
}

/**
 * @param {Make} make
 * @param {Texts} texts
 * @param {ChainResult} result
 */
function details(make, texts, result) {
  const match = result.comparison === "identificador coincidente";
  const rows = [
    [texts.format, String(result.format)],
    [texts.receiptId, safeText(result.receipt_id)],
    [texts.comparison, match ? texts.comparisonMatch : texts.comparisonPending],
  ];
  const list = make("dl");
  list.dataset.comparison = result.comparison;
  for (const [name, value] of rows)
    list.append(make("dt", "", name), make("dd", "", value));
  return make("section", "", "", [
    make("h3", "", texts.detailsTitle),
    list,
    make("h3", "", texts.signerTitle),
    make("p", "", texts.signerText),
  ]);
}

/**
 * Una entrada de la lista: un mensaje revelado o un tramo de huecos.
 * @param {Make} make
 * @param {Texts} texts
 * @param {RevealedLine | Gap} group
 * @param {boolean} show Mostrar alias y texto.
 */
function entry(make, texts, group, show) {
  if (group.kind === "gap") {
    const template = group.from === group.to ? texts.gapOne : texts.gapMany;
    const gap = make("li", "gap", fill(template, group));
    gap.dataset.from = String(group.from);
    gap.dataset.to = String(group.to);
    return gap;
  }
  const position = fill(texts.position, { n: group.position });
  const label = show ? texts.revealed : texts.hiddenUntilShown;
  const item = make("li", "revealed", "", [
    make("span", "position", `${position} · ${label}`),
  ]);
  item.dataset.position = String(group.position);
  if (show)
    item.append(
      make("span", "alias", safeText(group.alias)),
      make("p", "message", safeText(group.text)),
    );
  return item;
}

/**
 * Mensajes y huecos, con el botón que muestra u oculta alias y texto.
 * @param {Make} make
 * @param {Texts} texts
 * @param {Line[]} lines
 */
function messages(make, texts, lines) {
  const groups = grouped(lines);
  const revealed = lines.filter((line) => line.kind === "revealed").length;
  const hidden = lines.length - revealed;
  const summary = [
    counted(revealed, texts.revealedOne, texts.revealedMany),
    counted(hidden, texts.privateOne, texts.privateMany),
  ].join(" ");
  const list = make("ol", "lines");
  const toggle = make("button", "secondary", texts.showText);
  toggle.type = "button";
  toggle.hidden = revealed === 0;
  /** @param {boolean} show */
  const paint = (show) => {
    toggle.textContent = show ? texts.hideText : texts.showText;
    toggle.setAttribute("aria-expanded", String(show));
    list.replaceChildren(
      ...groups.map((group) => entry(make, texts, group, show)),
    );
  };
  toggle.addEventListener("click", () =>
    paint(toggle.getAttribute("aria-expanded") !== "true"),
  );
  paint(false);
  return make("section", "", "", [
    make("h3", "", texts.linesTitle),
    make("p", "", summary),
    toggle,
    list,
  ]);
}

/**
 * Avisos de alcance: qué no acredita un recibo válido.
 * @param {Make} make
 * @param {Texts} texts
 * @param {ChainResult} result
 */
function notices(make, texts, result) {
  const section = make("section", "notices", "", [
    make("h3", "", texts.noticesTitle),
    make("p", "", texts.scope),
    make("p", "", texts.gaps),
  ]);
  if (result.format === 2) section.append(make("p", "", texts.padding));
  return section;
}

/**
 * Resultado de una comprobación completada.
 * @param {Make} make
 * @param {Texts} texts
 * @param {ChainResult} result
 * @returns {HTMLElement[]}
 */
export const resultView = (make, texts, result) => [
  verdict(make, "valid", texts.validTitle, texts.validText),
  notices(make, texts, result),
  messages(make, texts, result.lines),
  details(make, texts, result),
];

/**
 * Rechazo: código estable y archivo responsable, sin contenido de los archivos.
 * @param {Make} make
 * @param {Texts} texts
 * @param {ErrorCode} code
 * @param {number | null} file
 * @returns {HTMLElement[]}
 */
export function failureView(make, texts, code, file) {
  const failed = NOT_A_VERDICT.includes(code);
  const box = verdict(
    make,
    "invalid",
    failed ? texts.failedTitle : texts.invalidTitle,
    failed ? texts.failedText : texts.invalidText,
  );
  box.setAttribute("role", "alert");
  box.dataset.code = code;
  box.append(make("p", "", texts.errors[code]));
  const name = file === null ? undefined : texts.files[file - 1];
  const where = name ? ` · ${fill(texts.errorFile, { file: name })}` : "";
  box.append(
    make("p", "code", `${fill(texts.errorCode, { code })}${where}`),
    make("p", "", texts.noContent),
  );
  if (name) box.dataset.file = String(file);
  return [box];
}
