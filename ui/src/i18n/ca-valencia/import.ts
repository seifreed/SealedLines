// Importación en valenciano: ayuda de lectura, revisión, tramo y borrador.
import type { Messages } from "../messages";
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("ca-valencia");
const numbers = numbersFor("ca-valencia", ".");

export const importHelp: Messages["importHelp"] = {
  title: "No hem pogut llegir este fitxer",
  reasons: {
    input: () =>
      "Eixe fitxer no es pot obrir com a conversa. Pot ser que siga una carpeta, un fitxer comprimit o un altre tipus de fitxer.",
    encoding: () =>
      "El fitxer no conté text que puguem llegir. Pot ser que s'haja obert i guardat amb un altre programa després d'exportar-lo.",
    header: () =>
      "No reconeixem este fitxer com una conversa exportada de WhatsApp. Les línies no comencen amb la data, l'hora i el nom com en una exportació.",
    json: () =>
      "No reconeixem este fitxer com un xat exportat de Telegram. Ha de ser el fitxer result.json d'un sol xat, no de tot el compte.",
    size: ({ maxBytes }) =>
      `El fitxer ocupa més de ${numbers.megabytes(maxBytes)} MB. No n'hem llegit només una part: no s'ha llegit res.`,
    count: ({ maxRecords }) =>
      `La conversa té més de ${numbers.integer(maxRecords)} missatges. No n'hem llegit només una part: no s'ha llegit res.`,
  },
  expectedTitle: "Quin fitxer esperàvem",
  expected:
    "El fitxer de text (acaba en .txt) que crea WhatsApp amb «Exporta el xat», o el fitxer result.json que crea Telegram Desktop en exportar un xat. Si WhatsApp t'ha donat un fitxer comprimit (.zip), obri'l primer i tria el .txt que hi ha dins.",
  whatsappTitle: "Com exportar el xat des de WhatsApp",
  whatsapp: [
    "Obri el xat al teu telèfon.",
    "A Android, toca els tres punts, després «Més» i «Exporta el xat». A iPhone, toca el nom del contacte o del grup i baixa fins a «Exporta el xat».",
    "Quan ho pregunti, tria l'opció sense fitxers multimèdia: només cal el text.",
    "Guarda el fitxer en este ordinador i torna a polsar «Importa una conversa».",
  ],
  telegramTitle: "Com exportar el xat des de Telegram Desktop",
  telegram: [
    "Obri el xat, polsa els tres punts i tria «Exporta l'historial del xat».",
    "Desmarca fotos, vídeos i la resta de fitxers i tria el format «JSON».",
    "Tria ací el fitxer result.json de la carpeta que es crea.",
  ],
  untouched:
    "<strong>No s'ha guardat res.</strong> El teu fitxer continua on estava, sense canvis, i l'aplicació no en conserva cap còpia.",
};

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `línia ${first}` : `línies ${first}–${last}`;

export const review: Messages["review"] = {
  eyebrow: "Només tu · revisió del fitxer en memòria",
  title: "Revisa abans de fixar el tram",
  sources: {
    android: "WhatsApp (format d'Android)",
    ios: "WhatsApp (format d'iPhone)",
    telegram: "Telegram Desktop",
  },
  summary: (total, source) =>
    `${plural(total, {
      one: `${total} registre`,
      other: `${total} registres`,
    })} · origen: ${source}. Els esdeveniments i els adjunts són barreres. No es poden saltar.`,
  dateQuestion: {
    title: "Com estan escrites les dates d'este fitxer?",
    body: (first, second) =>
      `Al fitxer hi apareix la data «${first}/${second}» i res no permet saber quin número és el dia. No ho endevinem: tria-ho tu.`,
    option: (day, month) => `Dia ${day} del mes ${month}`,
    pending: "Fins que no tries no es pot revisar cap tram.",
  },
  dateOrder: {
    day_month:
      "Les dates es lligen com a dia/mes/any: el mateix fitxer ho demostra.",
    month_day:
      "Les dates es lligen com a mes/dia/any: el mateix fitxer ho demostra.",
    year_first: "Les dates es lligen com a any, mes i dia.",
  },
  search: "Busca en este fitxer",
  searchSubmit: "Busca",
  record: (record, fileLines, barrier) =>
    `Registre ${record}${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Barrera" : ""}`,
  truncated:
    "Vista limitada per longitud. Este registre és una barrera; el fitxer no s'ha retallat.",
  invisible: "Mostra els caràcters invisibles com a codis",
  invisibleCode: (code) => `[${code}]`,
  markBarrier: "Marca com a esdeveniment o adjunt",
  previous: "Anterior",
  next: "Següent",
  first: "Primer registre",
  last: "Últim registre (inclòs)",
  prepare: "Revisa el tram continu",
  cancel: "Cancel·la la importació",
};

export const range: Messages["range"] = {
  title: "Confirma la interpretació",
  note: "Els noms, els telèfons o altres dades escrites dins dels missatges continuaran visibles si els compartixes. Si la separació entre autor i cos és incorrecta, cancel·la o tria un altre tram.",
  checks: {
    boundaries: "He comprovat on comença i on acaba cada missatge.",
    participants:
      "He comprovat els participants i els àlies. No hi ha etiquetes indistingibles.",
    warnings: "He revisat els advertiments i entenc els límits del fitxer.",
  },
  change: "Canvia el tram",
  accept: "Accepta la interpretació i descarta el fitxer",
};

export const draft: Messages["draft"] = {
  eyebrow: "Només tu · esborrany sense guardar",
  title: "Tria el que compartiràs",
  label: "Etiqueta privada del destinatari",
  placeholder: "Per exemple, Redacció A",
  labelNote:
    "Utilitza una etiqueta breu sense noms reals. No viatja mai al fitxer.",
  share: (position) => `Compartix el missatge ${position}`,
  count: (chosen, total) =>
    `Compartiràs ${chosen} de ${plural(total, {
      one: `${total} missatge`,
      other: `${total} missatges`,
    })}.`,
  discard: "Descarta l'esborrany",
  preview: "Mira-ho com a destinatari",
};
