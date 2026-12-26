// Vistas del resultado: veredicto, datos del recibo, mensajes, huecos y avisos. Son funciones de
// lo que reciben: no guardan estado ni lo leen del DOM.
import { isVerdict } from "../errors.mjs";
import { shownParts } from "./dom.mjs";
import { fill } from "./texts.mjs";

/**
 * @import { ErrorCode, FileIndex } from "../errors.mjs"
 * @import { ChainResult, Line, RevealedLine } from "../types.mjs"
 * @import { Make } from "./dom.mjs"
 * @import { Texts } from "./texts.mjs"
 */

/**
 * Tramo de posiciones consecutivas que no se revelan.
 * @typedef {{ kind: "gap", from: number, to: number }} Gap
 */

/**
 * Si alias y texto de los mensajes revelados están a la vista, y cómo se pide cambiarlo. El
 * estado es de la sesión: la vista lo pinta y avisa de la pulsación.
 * @typedef {object} TextDisplay
 * @property {boolean} shown
 * @property {() => void} toggle
 */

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
  const match = result.comparison === "matched";
  /** @type {[name: string, value: (HTMLElement | string)[]][]} */
  const rows = [
    [texts.format, [String(result.format)]],
    [texts.receiptId, shownParts(make, result.receipt_id)],
    [
      texts.comparison,
      [match ? texts.comparisonMatch : texts.comparisonPending],
    ],
  ];
  const list = make("dl");
  list.dataset.comparison = result.comparison;
  for (const [name, value] of rows)
    list.append(make("dt", "", name), make("dd", "", "", value));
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
  const item = make("li", "", "", [
    make("span", "position", `${position} · ${label}`),
  ]);
  item.dataset.position = String(group.position);
  if (show)
    item.append(
      make("span", "alias", "", shownParts(make, group.alias)),
      make("p", "message", "", shownParts(make, group.text)),
    );
  return item;
}

/**
 * Mensajes y huecos, con el botón que pide mostrar u ocultar alias y texto.
 * @param {Make} make
 * @param {Texts} texts
 * @param {Line[]} lines
 * @param {TextDisplay} text
 */
function messages(make, texts, lines, text) {
  const revealed = lines.filter((line) => line.kind === "revealed").length;
  const hidden = lines.length - revealed;
  const summary = [
    counted(revealed, texts.revealedOne, texts.revealedMany),
    counted(hidden, texts.privateOne, texts.privateMany),
  ].join(" ");
  const toggle = make(
    "button",
    "secondary",
    text.shown ? texts.hideText : texts.showText,
  );
  toggle.type = "button";
  toggle.hidden = revealed === 0;
  toggle.setAttribute("aria-expanded", String(text.shown));
  toggle.addEventListener("click", text.toggle);
  return make("section", "", "", [
    make("h3", "", texts.linesTitle),
    make("p", "", summary),
    toggle,
    make(
      "ol",
      "lines",
      "",
      grouped(lines).map((group) => entry(make, texts, group, text.shown)),
    ),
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
 * @param {TextDisplay} text
 * @returns {HTMLElement[]}
 */
export const resultView = (make, texts, result, text) => [
  verdict(make, "valid", texts.validTitle, texts.validText),
  notices(make, texts, result),
  messages(make, texts, result.lines, text),
  details(make, texts, result),
];

/**
 * Rechazo: código estable y archivo responsable, sin contenido de los archivos.
 * @param {Make} make
 * @param {Texts} texts
 * @param {ErrorCode} code
 * @param {FileIndex | null} file
 * @returns {HTMLElement[]}
 */
export function failureView(make, texts, code, file) {
  // «No válido» solo si el fallo dice algo del recibo; si no, la comprobación no se hizo.
  const rejected = isVerdict(code);
  const box = verdict(
    make,
    "invalid",
    rejected ? texts.invalidTitle : texts.failedTitle,
    rejected ? texts.invalidText : texts.failedText,
  );
  box.setAttribute("role", "alert");
  box.dataset.code = code;
  box.append(make("p", "", texts.errors[code]));
  // Sin archivo responsable no hay posición que nombrar: ninguna es la anterior a la primera.
  const name = texts.files[Number(file) - 1];
  const where = name ? ` · ${fill(texts.errorFile, { file: name })}` : "";
  box.append(
    make("p", "code", `${fill(texts.errorCode, { code })}${where}`),
    make("p", "", texts.noContent),
  );
  if (name) box.dataset.file = String(file);
  return [box];
}
