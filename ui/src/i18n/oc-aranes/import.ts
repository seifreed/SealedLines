// Importación en aranés: ayuda de lectura, revisión, tramo y borrador.
import type { Messages } from "../messages";
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("oc-aranes");
const numbers = numbersFor("oc-aranes", " ");

export const importHelp: Messages["importHelp"] = {
  title: "Non auem pogut liéger aguest fichèr",
  reasons: {
    input: () =>
      "Aguest fichèr non se pòt cap daurir coma convèrsa. Dilhèu ei un dossièr, un fichèr comprimit o un aute tipe de fichèr.",
    encoding: () =>
      "Eth fichèr non conten cap de tèxte que pogam liéger. Dilhèu s'a dubèrt e sauvat damb un aute programa dempús d'exportar-lo.",
    header: () =>
      "Non arreconeishem cap aguest fichèr coma ua convèrsa exportada de WhatsApp. Es sues linhes non comencen cap damb era data, era ora e eth nòm coma en ua exportacion.",
    json: () =>
      "Non arreconeishem cap aguest fichèr coma un chat exportat de Telegram. Que li cau èster eth fichèr result.json d'un solet chat, non cap de tot eth compde.",
    size: ({ maxBytes }) =>
      `Eth fichèr qu'ocupe mès de ${numbers.megabytes(maxBytes)} MB. Non n'auem cap liejut sonque ua part: non s'a liejut arren.`,
    count: ({ maxRecords }) =>
      `Era convèrsa qu'a mès de ${numbers.integer(maxRecords)} messatges. Non n'auem cap liejut sonque ua part: non s'a liejut arren.`,
  },
  expectedTitle: "Quin fichèr demoràuem",
  expected:
    "Eth fichèr de tèxte (qu'acabe en .txt) que cree WhatsApp damb «Exportar chat», o eth fichèr result.json que cree Telegram Desktop en exportar un chat. Se WhatsApp t'a balhat un fichèr comprimit (.zip), daurís-lo prumèr e tria eth .txt que i a laguens.",
  whatsappTitle: "Com exportar eth chat de WhatsApp estant",
  whatsapp: [
    "Daurís eth chat en tòn telefon.",
    "En Android, tòca es tres punts, dempús «Mès» e «Exportar chat». En iPhone, tòca eth nòm deth contacte o deth grop e baisha enquia «Exportar chat».",
    "Quan ac demane, tria era opcion sense fichèrs multimèdia: sonque cau eth tèxte.",
    "Sauva eth fichèr en aguest ordinador e torna a prémer «Importar ua convèrsa».",
  ],
  telegramTitle: "Com exportar eth chat de Telegram Desktop estant",
  telegram: [
    "Daurís eth chat, prem es tres punts e tria «Exportar er istoric deth chat».",
    "Desmarca fòtos, vidèos e es auti fichèrs e tria eth format «JSON».",
    "Tria aciu eth fichèr result.json deth dossièr que se cree.",
  ],
  untouched:
    "<strong>Non s'a sauvat arren.</strong> Eth tòn fichèr que seguís a on ère, sense cambis, e era aplicacion non ne sauve cap de còpia.",
};

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `linha ${first}` : `linhes ${first}–${last}`;

export const review: Messages["review"] = {
  eyebrow: "Sonque tu · revision deth fichèr en memòria",
  title: "Revisa abans de fixar eth tram",
  sources: {
    android: "WhatsApp (format d'Android)",
    ios: "WhatsApp (format d'iPhone)",
    telegram: "Telegram Desktop",
  },
  summary: (total, source) =>
    `${plural(total, {
      one: `${total} registre`,
      other: `${total} registres`,
    })} · origina: ${source}. Es eveniments e es adjunts que son barrères. Non se pòden cap sautar.`,
  dateQuestion: {
    title: "Com son escrites es dates d'aguest fichèr?",
    body: (first, second) =>
      `En fichèr qu'apareish era data «${first}/${second}» e arren en eth permet de saber quin numèro ei eth dia. Non ac endonviam cap: tria-lo tu.`,
    option: (day, month) => `Dia ${day} deth mes ${month}`,
    pending: "Enquia que tries non se pòt revisar cap de tram.",
  },
  dateOrder: {
    day_month:
      "Es dates que se liegen coma dia/mes/an: eth pròpri fichèr qu'ac demòstre.",
    month_day:
      "Es dates que se liegen coma mes/dia/an: eth pròpri fichèr qu'ac demòstre.",
    year_first: "Es dates que se liegen coma an, mes e dia.",
  },
  search: "Cercar en aguest fichèr",
  searchSubmit: "Cercar",
  record: (record, fileLines, barrier) =>
    `Registre ${record}${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Barrèra" : ""}`,
  truncated:
    "Vista limitada per longitud. Aguest registre qu'ei ua barrèra; non s'a retalhat cap eth fichèr.",
  invisible: "Veir es caractèrs invisibles coma còdis",
  invisibleCode: (code) => `[${code}]`,
  markBarrier: "Mercar coma eveniment o adjunt",
  previous: "Anterior",
  next: "Següent",
  first: "Prumèr registre",
  last: "Darrèr registre (includit)",
  prepare: "Revisar eth tram contunh",
  cancel: "Anullar era importacion",
};

export const range: Messages["range"] = {
  title: "Confirma era interpretacion",
  note: "Es nòms, telefons o d'autes donades escrites laguens des messatges que seguiràn visibles se les compartisses. S'era separacion entre autor e còs ei incorrècta, anulla o tria un aute tram.",
  checks: {
    boundaries: "Qu'è comprovat a on comence e acabe cada messatge.",
    participants:
      "Qu'è comprovat participants e alias. Non i a cap d'etiquetes indistinguibles.",
    warnings:
      "Qu'è revisat es avertiments e que compreni es limits deth fichèr.",
  },
  change: "Cambiar eth tram",
  accept: "Acceptar era interpretacion e descartar eth fichèr",
};

export const draft: Messages["draft"] = {
  eyebrow: "Sonque tu · esbòs sense sauvar",
  title: "Tria çò que vas a compartir",
  label: "Etiqueta privada deth destinatari",
  placeholder: "Per exemple, Redaccion A",
  labelNote:
    "Tie ua etiqueta brèu sense nòms reaus. Non viatge jamès en fichèr.",
  share: (position) => `Compartir eth messatge ${position}`,
  count: (chosen, total) =>
    `Que vas a compartir ${chosen} de ${plural(total, {
      one: `${total} messatge`,
      other: `${total} messatges`,
    })}.`,
  discard: "Descartar er esbòs",
  preview: "Veir coma destinatari",
};
