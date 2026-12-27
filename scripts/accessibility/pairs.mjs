// Qué pares «texto, fondo» se miden en una hoja y con qué resultado. Un selector que pinta
// texto y fondo se mide solo; los demás deben constar en la lista de la superficie. Lo que
// pinta un color y no entra en ningún par es un fallo: una regla nueva no queda sin medir.
import assert from "node:assert/strict";
import { MINIMUM_RATIO, ratio } from "./contrast.mjs";
import { bearsColor, color, paints, rulesFor } from "./css.mjs";

/** @import { Rules, Sheet } from "./css.mjs" */

/**
 * Par de selectores que la interfaz muestra juntos.
 * @typedef {[foreground: string, background: string]} Pair
 */

/**
 * Variante de una superficie: las condiciones (`@media (…)`) que se dan por cumplidas.
 * @typedef {{ name: string, conditions: string[] }} Theme
 */

/**
 * Lo que se mide de una hoja de estilos.
 * @typedef {object} Surface
 * @property {string} name Nombre con el que figura en el informe.
 * @property {string} stylesheet Ruta de la hoja, relativa a la raíz del repositorio.
 * @property {Theme[]} themes Variantes que se miden.
 * @property {Pair[]} contexts Texto que hereda su fondo de otro selector, o al revés.
 * @property {[selector: string, reason: string][]} bare Selectores que pintan un fondo sobre
 *   el que no se escribe texto, con su motivo.
 * @property {[condition: string, reason: string][]} unmeasured Condiciones con colores que no
 *   forman parte de ninguna variante, con su motivo.
 */

/**
 * Resultado de un par.
 * @typedef {object} Result
 * @property {string} surface
 * @property {string} theme
 * @property {string} foreground
 * @property {string} background
 * @property {number} ratio Razón de contraste, con dos decimales.
 */

/**
 * Pares que se miden, sin repetir: los selectores que pintan texto y fondo, y los de la lista.
 * @param {Rules} rules
 * @param {Pair[]} contexts
 * @param {string[]} bare Selectores exentos.
 * @returns {Pair[]}
 */
export function pairsOf(rules, contexts, bare = []) {
  /** @type {Pair[]} */
  const own = [...rules.keys()]
    .filter((selector) => !bare.includes(selector))
    .filter(
      (selector) =>
        paints(rules, selector, "color") &&
        paints(rules, selector, "background"),
    )
    .map((selector) => [selector, selector]);
  /** @type {Map<string, Pair>} */
  const unique = new Map();
  for (const pair of [...own, ...contexts]) unique.set(pair.join("\n"), pair);
  return [...unique.values()];
}

/**
 * Selectores que pintan un color y no entran en ningún par ni están exentos.
 * @param {Rules} rules
 * @param {Pair[]} pairs
 * @param {string[]} bare
 * @returns {string[]}
 */
export function unpaired(rules, pairs, bare = []) {
  const foregrounds = new Set(pairs.map(([foreground]) => foreground));
  const backgrounds = new Set(pairs.map(([, background]) => background));
  return [...rules.keys()]
    .filter((selector) => !bare.includes(selector))
    .flatMap((selector) => [
      ...(paints(rules, selector, "color") && !foregrounds.has(selector)
        ? [`${selector} (texto)`]
        : []),
      ...(paints(rules, selector, "background") && !backgrounds.has(selector)
        ? [`${selector} (fondo)`]
        : []),
    ]);
}

/**
 * Razón de contraste de cada par; falla si alguna no llega a 4,5:1.
 * @param {Rules} rules
 * @param {Pair[]} pairs
 * @returns {{ foreground: string, background: string, ratio: number }[]}
 */
export function contrasts(rules, pairs) {
  return pairs.map(([foreground, background]) => {
    const value = ratio(
      color(rules, foreground, "color"),
      color(rules, background, "background"),
    );
    assert.ok(
      value >= MINIMUM_RATIO,
      `${foreground} sobre ${background}: contraste ${value.toFixed(2)}`,
    );
    return { foreground, background, ratio: Number(value.toFixed(2)) };
  });
}

/**
 * Mide una superficie en todas sus variantes. Falla si un par no llega al mínimo, si algo que
 * pinta un color queda sin medir o si la descripción de la superficie ya no corresponde a la
 * hoja.
 * @param {Sheet} sheet Hoja de la superficie, ya leída.
 * @param {Surface} surface
 * @returns {Result[]}
 */
export function measureSurface(sheet, surface) {
  // Una exención vale por su motivo: sin él no se sabe si sigue siendo cierta.
  for (const [exempt, reason] of [...surface.bare, ...surface.unmeasured])
    assert.ok(reason, `${surface.name}: ${exempt} consta sin motivo`);
  const bare = surface.bare.map(([selector]) => selector);
  const themed = surface.themes.flatMap((theme) => theme.conditions);
  const skipped = surface.unmeasured.map(([condition]) => condition);
  for (const [condition, rules] of sheet.conditional)
    assert.ok(
      !bearsColor(rules) || [...themed, ...skipped].includes(condition),
      `${surface.name}: ${condition} cambia colores y no se mide`,
    );
  for (const condition of skipped)
    assert.ok(
      sheet.conditional.has(condition),
      `${surface.name}: la hoja no tiene la condición ${condition}`,
    );
  return surface.themes.flatMap((theme) => {
    const rules = rulesFor(sheet, theme.conditions);
    for (const selector of bare)
      assert.ok(
        paints(rules, selector, "background"),
        `${surface.name}: ${selector} ya no pinta un fondo`,
      );
    const pairs = pairsOf(rules, surface.contexts, bare);
    assert.deepEqual(
      unpaired(rules, pairs, bare),
      [],
      `${surface.name} (${theme.name}): colores sin medir`,
    );
    return contrasts(rules, pairs).map((result) => ({
      surface: surface.name,
      theme: theme.name,
      ...result,
    }));
  });
}
