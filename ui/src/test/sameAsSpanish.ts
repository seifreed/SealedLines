// Entradas que un idioma escribe igual que el castellano, y por qué. La prueba
// de paridad exige la lista exacta: una coincidencia que no esté aquí es un
// texto sin traducir, y una que sobre, una justificación que ya no hace falta.
import type { Locale } from "../i18n/locales";

/**
 * La marca y el nombre de un producto no se traducen en ningún idioma, y el
 * código de un carácter invisible se escribe igual en todos: «[U+200B]».
 */
const PROPER_NAMES = [
  "app.brand",
  "review.sources.telegram",
  "review.invisibleCode",
];

export const SAME_AS_SPANISH: Record<
  Exclude<Locale, "es">,
  readonly string[]
> = {
  // «Alias» es la misma palabra.
  en: [...PROPER_NAMES, "lines.alias"],
  // El porcentaje se escribe igual, y «Anterior» y «Barrera» son las mismas palabras.
  ca: [
    ...PROPER_NAMES,
    "exposure.percent",
    "review.previous",
    "review.barrier",
  ],
  // Como en catalán.
  "ca-valencia": [
    ...PROPER_NAMES,
    "exposure.percent",
    "review.previous",
    "review.barrier",
  ],
  // Los nombres propios, y «entrega», que el catálogo en euskera usa tal cual
  // («Lehen entrega») y da nombre al archivo.
  eu: [...PROPER_NAMES, "files.initial"],
  // Gallego y castellano comparten muchas palabras: cada entrada es gallego normativo que se escribe igual.
  gl: [
    ...PROPER_NAMES,
    "app.locked",
    "app.lock",
    "app.panic",
    "covered.uncover",
    "crash.reload",
    "confirm.back",
    "confirm.accept",
    "lines.position",
    "lines.alias",
    "exposure.label",
    "exposure.title",
    "exposure.percent",
    "panic.title",
    "duress.title",
    "duress.cancel",
    "unlock.submit.existing",
    "cases.duress",
    "review.sources.android",
    "review.sources.ios",
    "review.searchSubmit",
    "review.previous",
    "draft.preview",
    "caseFile.untitled",
    "caseFile.checked.identifier",
    "caseFile.comparison.states.discrepancia",
    "caseFile.previous.context",
    "caseFile.authorized.label",
    "caseFile.requests.states.cancelada",
    "caseFile.operations.initial.written",
    "caseFile.operations.other.written",
    "preview.eyebrow.outgoing",
    "preview.title.delivery",
    "preview.cumulative",
    "codes.kinds.request",
    "codes.kinds.grant",
    "codes.position",
    "codes.previous",
    "scan.progress",
    "scan.progressLabel",
    "scan.back",
    "core.refusals.no_case",
    "core.refusals.no_draft",
    "core.labels.receipt",
    // Nombres de archivo sin tildes: «entrega» y «ampliacion».
    "files.initial",
    "files.grant",
  ],
  // Palabras comunes al aranés y al castellano.
  "oc-aranes": [
    ...PROPER_NAMES,
    "crash.reload",
    "confirm.accept",
    "lines.alias",
    "exposure.percent",
    "review.previous",
    // Nombre de archivo sin tildes: «ampliacion».
    "files.grant",
  ],
};
