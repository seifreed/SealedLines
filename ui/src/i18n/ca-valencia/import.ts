// Importación en valenciano: ayuda de lectura, revisión, tramo y borrador.
import type { Catalog } from "../messages";

export const importHelp: Catalog["importHelp"] = {
  title: "No hem pogut llegir este fitxer",
  reasons: {
    input:
      "Eixe fitxer no es pot obrir com a conversa. Pot ser que siga una carpeta, un fitxer comprimit o un altre tipus de fitxer.",
    encoding:
      "El fitxer no conté text que puguem llegir. Pot ser que s'haja obert i guardat amb un altre programa després d'exportar-lo.",
    header:
      "No reconeixem este fitxer com una conversa exportada de WhatsApp. Les línies no comencen amb la data, l'hora i el nom com en una exportació.",
    json: "No reconeixem este fitxer com un xat exportat de Telegram. Ha de ser el fitxer result.json d'un sol xat, no de tot el compte.",
    size: "El fitxer ocupa més de {mebibytes} MiB. No n'hem llegit només una part: no s'ha llegit res.",
    count:
      "La conversa té més de {records} missatges. No n'hem llegit només una part: no s'ha llegit res.",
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

export const review: Catalog["review"] = {
  eyebrow: "Només tu · revisió del fitxer en memòria",
  title: "Revisa abans de fixar el tram",
  sources: {
    android: "WhatsApp (format d'Android)",
    ios: "WhatsApp (format d'iPhone)",
    telegram: "Telegram Desktop",
  },
  summary: {
    one: "{count} registre · origen: {source}. Els esdeveniments i els adjunts són barreres. No es poden saltar.",
    other:
      "{count} registres · origen: {source}. Els esdeveniments i els adjunts són barreres. No es poden saltar.",
  },
  dateQuestion: {
    title: "Com estan escrites les dates d'este fitxer?",
    body: "Al fitxer hi apareix la data «{first}/{second}» i res no permet saber quin número és el dia. No ho endevinem: tria-ho tu.",
    option: "Dia {day} del mes {month}",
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
  /** Título de un registro: sin líneas que citar, con una o con un intervalo. */
  record: {
    plain: "Registre {record}",
    line: "Registre {record} · línia {first}",
    lines: "Registre {record} · línies {first}–{last}",
  },
  /** Título de un registro que es una barrera. */
  barrier: "{title} · Barrera",
  truncated:
    "Vista limitada per longitud. Este registre és una barrera; el fitxer no s'ha retallat.",
  invisible: "Mostra els caràcters invisibles com a codis",
  invisibleCode: "[{code}]",
  markBarrier: "Marca com a esdeveniment o adjunt",
  previous: "Anterior",
  next: "Següent",
  first: "Primer registre",
  last: "Últim registre (inclòs)",
  prepare: "Revisa el tram continu",
  cancel: "Cancel·la la importació",
};

export const range: Catalog["range"] = {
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

export const draft: Catalog["draft"] = {
  eyebrow: "Només tu · esborrany sense guardar",
  title: "Tria el que compartiràs",
  label: "Etiqueta privada del destinatari",
  placeholder: "Per exemple, Redacció A",
  labelNote:
    "Utilitza una etiqueta breu sense noms reals. No viatja mai al fitxer.",
  share: "Compartix el missatge {position}",
  count: {
    one: "Compartiràs {chosen} de {count} missatge.",
    other: "Compartiràs {chosen} de {count} missatges.",
  },
  discard: "Descarta l'esborrany",
  preview: "Mira-ho com a destinatari",
};
