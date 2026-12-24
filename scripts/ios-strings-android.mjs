// Lectura de los `strings.xml` de Android para `scripts/ios-strings.mjs`: no toca el disco,
// recibe el texto de cada archivo.

/**
 * Un texto de Android: una frase o las formas de un plural por cantidad (`one`, `other`…).
 * @typedef {object} Entry
 * @property {boolean} translatable `false` si Android lo declara solo en el idioma de referencia.
 * @property {string | Record<string, string>} text
 */

/** @typedef {Map<string, Entry>} Resources Textos de un `strings.xml`, por nombre. */

/**
 * Lo que publica Android para un idioma de iOS.
 * @typedef {object} Language
 * @property {string} file Ruta de su `strings.xml`, con la que se cita en los errores.
 * @property {Resources} resources
 */

const COMMENT = /<!--[\s\S]*?-->/g;
const DECLARATION = /^\s*<\?xml[^>]*\?>/;
const ROOT = /^\s*<resources>([\s\S]*)<\/resources>\s*$/;
const ELEMENT =
  /<string\s+name="(\w+)"(\s+translatable="false")?\s*>([\s\S]*?)<\/string>|<plurals\s+name="(\w+)"\s*>([\s\S]*?)<\/plurals>/g;
const ITEM = /<item\s+quantity="(\w+)"\s*>([\s\S]*?)<\/item>/g;
const ENTITY = /&(\w+);/g;
/** @type {Record<string, string>} */
const ENTITIES = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };
/** Secuencias con barra que Android admite en un texto y aquí se entienden. */
const ESCAPE = /\\([\s\S])/g;
/** @type {Record<string, string>} */
const ESCAPES = { "'": "'", '"': '"', "\\": "\\", n: "\n", "@": "@", "?": "?" };
/**
 * Texto de un elemento de `strings.xml` tal como lo ve la aplicación.
 * @param {string} raw Contenido del elemento.
 * @param {string} where Archivo y clave, para el error.
 * @throws {Error} Si lleva marcado, comillas sin barra o una secuencia que aquí no se entiende:
 *   convertirlo a medias cambiaría el texto sin avisar.
 */
function androidText(raw, where) {
  if (/[<>]/.test(raw)) throw new Error(`${where}: lleva marcado`);
  const text = raw
    .trim()
    .replace(ENTITY, (entity, /** @type {string} */ name) => {
      const character = ENTITIES[name];
      if (character === undefined)
        throw new Error(`${where}: entidad desconocida ${entity}`);
      return character;
    });
  if (/(^|[^\\])(\\\\)*['"]/.test(text))
    throw new Error(`${where}: lleva comillas sin barra`);
  if (/\s{2,}|[\t\r\n]/.test(text))
    throw new Error(`${where}: lleva espacios que Android funde`);
  return text.replace(ESCAPE, (sequence, /** @type {string} */ escaped) => {
    const character = ESCAPES[escaped];
    if (character === undefined)
      throw new Error(`${where}: secuencia desconocida ${sequence}`);
    return character;
  });
}

/**
 * Formas de un `<plurals>`, por cantidad.
 * @param {string} items Contenido del elemento.
 * @param {string} where Archivo y clave, para el error.
 * @returns {Record<string, string>}
 */
function pluralForms(items, where) {
  /** @type {Record<string, string>} */
  const forms = {};
  for (const [, quantity = "", form = ""] of items.matchAll(ITEM))
    forms[quantity] = androidText(form, where);
  if (items.replace(ITEM, "").trim() !== "" || !("other" in forms))
    throw new Error(`${where}: el plural no se entiende`);
  return forms;
}

/**
 * Lee un `strings.xml`. Solo admite lo que estos archivos usan: `<string>` y `<plurals>` con sus
 * `<item>`. Cualquier otra cosa detiene la lectura en lugar de saltársela.
 * @param {string} xml
 * @param {string} file Nombre con el que se cita en los errores.
 * @returns {Resources}
 */
export function androidResources(xml, file) {
  const body = xml
    .replace(COMMENT, "")
    .replace(DECLARATION, "")
    .match(ROOT)?.[1];
  if (body === undefined) throw new Error(`${file}: no es un <resources>`);
  if (body.replace(ELEMENT, "").trim() !== "")
    throw new Error(`${file}: hay contenido que no se entiende`);
  /** @type {Resources} */
  const resources = new Map();
  for (const [, name, fixed, text, plural, items] of body.matchAll(ELEMENT)) {
    const key = name ?? plural ?? "";
    if (resources.has(key)) throw new Error(`${file}: «${key}» repetida`);
    const where = `${file}: «${key}»`;
    resources.set(
      key,
      text === undefined
        ? { translatable: true, text: pluralForms(items ?? "", where) }
        : { translatable: !fixed, text: androidText(text, where) },
    );
  }
  return resources;
}

/**
 * Textos que iOS debe llevar en un idioma: los traducibles, de ese idioma; los que Android declara
 * solo en el de referencia (nombres propios), de este.
 * @param {Language} reference
 * @param {Language} language
 * @returns {Resources}
 * @throws {Error} Si al idioma le falta una clave traducible, tiene una que la referencia no o
 *   declara como plural lo que la referencia declara como frase.
 */
export function textsFor(reference, language) {
  if (language !== reference) {
    for (const name of language.resources.keys()) {
      if (reference.resources.get(name)?.translatable !== true)
        throw new Error(
          `${language.file}: «${name}» no es traducible en ${reference.file}`,
        );
    }
  }
  /** @type {Resources} */
  const texts = new Map();
  for (const [name, entry] of reference.resources) {
    const own = entry.translatable ? language.resources.get(name) : entry;
    if (own === undefined) throw new Error(`${language.file}: falta «${name}»`);
    // Las formas de un plural son las de cada idioma (el catalán tiene `many`); lo que no
    // puede cambiar es que una frase pase a ser plural o al revés.
    if (typeof own.text !== typeof entry.text)
      throw new Error(`${language.file}: «${name}» no es de la misma clase`);
    texts.set(name, own);
  }
  return texts;
}
