// Datos de muestra para llamar a cada frase con datos del catálogo. Son
// reconocibles a propósito: así se comprueba que llegan al texto traducido.

type Args = readonly unknown[];

/** Llamadas de muestra de cada entrada que es una función, por su ruta. */
const LIMITS = { maxBytes: 10_485_760, maxRecords: 50_000 };
const SCRIPT = [
  { delivered: "07", requested: "08", withheld: ["09"] },
  { delivered: "07", requested: "08", withheld: ["05", "09"] },
];

export const SAMPLES: Readonly<Record<string, readonly Args[]>> = {
  "app.zoomIn": [[200]],
  "app.zoomOut": [[100]],
  "demo.stages.delivered": SCRIPT.map((script) => [script]),
  "demo.stages.requested": SCRIPT.map((script) => [script]),
  "demo.stages.granted": SCRIPT.map((script) => [script]),
  "demo.request": [["08"]],
  "demo.approve": [["08"]],
  "importHelp.reasons.input": [[LIMITS]],
  "importHelp.reasons.encoding": [[LIMITS]],
  "importHelp.reasons.header": [[LIMITS]],
  "importHelp.reasons.json": [[LIMITS]],
  "importHelp.reasons.size": [[LIMITS]],
  "importHelp.reasons.count": [[LIMITS]],
  "review.invisibleCode": [["U+200B"]],
  "pager.page": [[7]],
  "lines.position": [[7]],
  "lines.alias": [["K"]],
  "exposure.percent": [["66,7"]],
  "unlock.advice": [[15, 512]],
  "demo.file": [[3]],
  "codes.eyebrow": [["‹clase›"]],
  "codes.instructions": [
    [1, 913],
    [7, 913],
  ],
  "codes.position": [[3, 7]],
  "scan.progress": [[3, 7]],
  "caseFile.request.message": [["07"]],
  "caseFile.request.title": [["07"]],
  "caseFile.previous.context": [["07"]],
  "caseFile.previous.title": [["07"]],
  "caseFile.authorized.count": [
    [1, 1],
    [3, 7],
  ],
  "caseFile.requests.row": [["07", "‹estado›"]],
  "caseFile.operations.other.written": [["‹operación›"]],
  "caseFile.operations.other.pending": [["‹operación›"]],
  "preview.positions": [[["02", "03"]], [["02", "03", "04"]]],
  "preview.title.grant": [
    ["07", 1],
    ["07 · 08", 2],
  ],
  "preview.summary.labelled": [[1], [2]],
  "preview.summary.plain": [
    ["07", 1],
    ["07 · 08", 2],
  ],
  "review.summary": [
    [1, "‹origen›"],
    [250, "‹origen›"],
  ],
  "review.dateQuestion.body": [[3, 4]],
  "review.dateQuestion.option": [[3, 4]],
  "review.record": [
    [5, [7, 7], false],
    [5, [7, 9], true],
    [5, null, false],
  ],
  "draft.share": [["07"]],
  "draft.count": [
    [1, 1],
    [3, 7],
  ],
};

/** Los datos de una llamada, como texto: lo que debe verse en la frase. */
export function dataOf(args: Args): string[] {
  return args
    .flatMap((arg): unknown[] =>
      typeof arg === "object" && arg !== null && !Array.isArray(arg)
        ? Object.values(arg as Record<string, unknown>)
        : [arg],
    )
    .flat()
    .filter((arg) => typeof arg === "string" || typeof arg === "number")
    .map(String);
}
