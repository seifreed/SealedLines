// Todos los textos de la página, por idioma. Para traducirla basta añadir otra entrada con las
// mismas claves; `{n}`, `{from}`, `{to}`, `{code}` y `{file}` se sustituyen al pintar.

/** @import { ErrorCode } from "../errors.mjs" */

const es = {
  title: "Comprobar un recibo de SealedLines",
  lead: "Comprueba aquí el archivo que te han enviado. No hace falta instalar nada.",
  offline:
    "Esta página funciona sin conexión: el archivo no sale de tu equipo y no se envía a ningún sitio.",
  unsupported:
    "Este navegador no puede comprobar recibos. Abre este archivo con una versión reciente de Firefox, Chrome, Edge o Safari.",
  step1: "Elige el archivo",
  step2: "Comprueba",
  step3: "Lee el resultado",
  initialLabel: "Archivo recibido (.slines)",
  dropHint: "También puedes arrastrarlo y soltarlo aquí.",
  chosen: "Archivo elegido: {name}",
  moreSummary: "Tengo también una ampliación o una referencia para cotejar",
  moreHelp:
    "Si después pediste más contexto, añade la petición que enviaste y la ampliación que recibiste. Hacen falta las dos.",
  requestLabel: "Petición que enviaste (.slines)",
  grantLabel: "Ampliación que recibiste (.slines)",
  expectedLabel: "Referencia del recibo que te dieron por otro medio",
  expectedHelp:
    "Si quien te envió el archivo te dictó o te mostró la referencia en persona o por otro canal, escríbela para cotejarla.",
  check: "Comprobar",
  checking: "Comprobando…",
  reset: "Empezar de nuevo",
  noResult: "Todavía no has comprobado ningún archivo.",
  validTitle: "Válido",
  validText:
    "Las firmas son correctas y lo que se muestra coincide exactamente con lo que se firmó.",
  invalidTitle: "No válido",
  invalidText:
    "El archivo no supera la comprobación. No te fíes de su contenido.",
  failedTitle: "No se pudo comprobar",
  failedText:
    "La comprobación no ha terminado. No es un resultado sobre el recibo.",
  noContent: "No se muestra contenido.",
  errorCode: "Código: {code}",
  errorFile: "Archivo: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["el archivo recibido", "la petición", "la ampliación"],
  detailsTitle: "Datos del recibo",
  format: "Formato",
  receiptId: "Referencia del recibo",
  comparison: "Cotejo de la referencia",
  comparisonPending:
    "Pendiente: no has indicado ninguna referencia con la que compararla.",
  comparisonMatch: "Coincide con la referencia que has escrito.",
  signerTitle: "Quién firma",
  signerText:
    "El archivo trae su propia clave pública: la firma demuestra que todo procede de quien creó este recibo, no quién es esa persona. Para saberlo, compara la referencia del recibo con la que te dé esa persona por otro medio.",
  linesTitle: "Mensajes y huecos",
  revealedOne: "Se revela 1 mensaje.",
  revealedMany: "Se revelan {n} mensajes.",
  privateOne: "1 posición no se revela.",
  privateMany: "{n} posiciones no se revelan.",
  showText: "Mostrar los mensajes revelados",
  hideText: "Ocultar los mensajes revelados",
  position: "Posición {n}",
  revealed: "Mensaje revelado",
  hiddenUntilShown: "Mensaje revelado (texto oculto)",
  gapOne: "Posición {from}: no revelada",
  gapMany: "Posiciones {from} a {to}: no reveladas",
  noticesTitle: "Qué significa y qué no",
  scope:
    "Válido quiere decir que el archivo es coherente con lo que se firmó. No es un certificado de autenticidad de WhatsApp: no acredita quién escribió los mensajes, la identidad de nadie, las fechas, el origen ni que el chat esté completo.",
  gaps: "Los huecos son mensajes que quien envía ha decidido no revelar. No se puede saber qué dicen.",
  padding:
    "Formato 2: el número de posiciones es un tamaño fijo y una posición no revelada puede ser relleno sin mensaje. No indica cuántos mensajes tiene la conversación.",
  /** @type {Record<ErrorCode, string>} */
  errors: {
    E_USAGE:
      "Para comprobar una ampliación hacen falta los dos archivos: la petición y la ampliación.",
    E_READ: "No se pudo leer el archivo. Vuelve a elegirlo.",
    E_SIZE: "El archivo está vacío o es demasiado grande para ser un recibo.",
    E_ENCODING: "El archivo no es texto válido. Puede estar dañado.",
    E_JSON: "El archivo no tiene el formato de un recibo. Puede estar dañado.",
    E_SCHEMA:
      "El archivo no tiene la estructura de un recibo de SealedLines o es de una versión que esta página no conoce.",
    E_KIND:
      "El archivo no es del tipo esperado en ese lugar. Comprueba que has puesto cada archivo en su casilla.",
    E_KEY: "La clave pública que trae el archivo no es válida.",
    E_OUTER_SIGNATURE:
      "La firma de la entrega no es correcta: el archivo se ha modificado o está dañado.",
    E_RECEIPT_SIGNATURE:
      "La firma del recibo no es correcta: el archivo se ha modificado o está dañado.",
    E_PROFILE: "El contenido firmado no cumple las reglas del formato.",
    E_RECEIPT_ID:
      "La referencia declarada no corresponde al recibo que contiene.",
    E_SD_JWT:
      "Lo revelado no corresponde a lo firmado: el archivo se ha modificado.",
    E_DISCLOSURE: "Un mensaje revelado no es válido o está repetido.",
    E_POSITION:
      "Las posiciones declaradas no coinciden con las reveladas, o la petición pide una posición que ya estaba revelada.",
    E_CHAIN: "La petición o la ampliación pertenecen a otro recibo.",
    E_REQUEST_MISMATCH: "La ampliación no responde a esa petición.",
    E_RECEIPT_MISMATCH:
      "La referencia del recibo no coincide con la que has escrito. Puede no ser el recibo que esperabas.",
    E_SCHEMAS_UNAVAILABLE: "Esta página está incompleta. Vuelve a descargarla.",
    E_DEPENDENCIES: "Esta página está incompleta. Vuelve a descargarla.",
    E_INTERNAL: "Ha ocurrido un fallo inesperado en la página.",
  },
};

/**
 * Textos de un idioma.
 * @typedef {typeof es} Texts
 */

/** @type {Record<string, Texts>} */
export const TEXTS = { es };
/** Idioma que se usa cuando la página declara uno sin catálogo. */
export const FALLBACK = es;

/**
 * Sustituye los marcadores `{clave}` de un texto.
 * @param {string} template
 * @param {Record<string, string | number>} values
 * @returns {string}
 */
export const fill = (template, values) =>
  template.replace(/\{(\w+)\}/g, (marker, key) =>
    Object.hasOwn(values, key) ? String(values[key]) : marker,
  );
