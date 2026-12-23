// Importación en gallego: ayuda de lectura, revisión, tramo y borrador.
import type { Messages } from "../messages";
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("gl");
const numbers = numbersFor("gl", " ");

export const importHelp: Messages["importHelp"] = {
  title: "Non puidemos ler este ficheiro",
  reasons: {
    input: () =>
      "Ese ficheiro non se pode abrir como conversa. Pode que sexa un cartafol, un ficheiro comprimido ou un tipo de ficheiro distinto.",
    encoding: () =>
      "O ficheiro non contén texto que poidamos ler. Pode que se abrise e se gardase con outro programa despois de exportalo.",
    header: () =>
      "Non recoñecemos este ficheiro como unha conversa exportada de WhatsApp. As súas liñas non comezan coa data, a hora e o nome como nunha exportación.",
    json: () =>
      "Non recoñecemos este ficheiro como un chat exportado de Telegram. Ten que ser o ficheiro result.json dun só chat, non de toda a conta.",
    size: ({ maxBytes }) =>
      `O ficheiro ocupa máis de ${numbers.megabytes(maxBytes)} MB. Non lemos só unha parte: non se leu nada.`,
    count: ({ maxRecords }) =>
      `A conversa ten máis de ${numbers.integer(maxRecords)} mensaxes. Non lemos só unha parte: non se leu nada.`,
  },
  expectedTitle: "Que ficheiro agardabamos",
  expected:
    "O ficheiro de texto (remata en .txt) que crea WhatsApp con «Exportar chat», ou o ficheiro result.json que crea Telegram Desktop ao exportar un chat. Se WhatsApp che deu un ficheiro comprimido (.zip), ábreo primeiro e elixe o .txt que hai dentro.",
  whatsappTitle: "Como exportar o chat desde WhatsApp",
  whatsapp: [
    "Abre o chat no teu teléfono.",
    "En Android, toca os tres puntos, despois «Máis» e «Exportar chat». En iPhone, toca o nome do contacto ou do grupo e baixa ata «Exportar chat».",
    "Cando pregunte, elixe a opción sen ficheiros multimedia: só fai falta o texto.",
    "Garda o ficheiro neste ordenador e volve premer «Importar unha conversa».",
  ],
  telegramTitle: "Como exportar o chat desde Telegram Desktop",
  telegram: [
    "Abre o chat, preme os tres puntos e elixe «Exportar o historial do chat».",
    "Desmarca fotos, vídeos e demais ficheiros e elixe o formato «JSON».",
    "Elixe aquí o ficheiro result.json do cartafol que se crea.",
  ],
  untouched:
    "<strong>Non se gardou nada.</strong> O teu ficheiro segue onde estaba, sen cambios, e a aplicación non conserva ningunha copia.",
};

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `liña ${first}` : `liñas ${first}–${last}`;

export const review: Messages["review"] = {
  eyebrow: "Só ti · revisión do ficheiro en memoria",
  title: "Revisa antes de fixar o tramo",
  sources: {
    android: "WhatsApp (formato de Android)",
    ios: "WhatsApp (formato de iPhone)",
    telegram: "Telegram Desktop",
  },
  summary: (total, source) =>
    `${plural(total, {
      one: `${total} rexistro`,
      other: `${total} rexistros`,
    })} · orixe: ${source}. Os eventos e os anexos son barreiras. Non se poden saltar.`,
  dateQuestion: {
    title: "Como están escritas as datas deste ficheiro?",
    body: (first, second) =>
      `No ficheiro aparece a data «${first}/${second}» e nada nel permite saber que número é o día. Non o adiviñamos: elíxeo ti.`,
    option: (day, month) => `Día ${day} do mes ${month}`,
    pending: "Ata que elixas non se pode revisar ningún tramo.",
  },
  dateOrder: {
    day_month: "As datas lense como día/mes/ano: o propio ficheiro demóstrao.",
    month_day: "As datas lense como mes/día/ano: o propio ficheiro demóstrao.",
    year_first: "As datas lense como ano, mes e día.",
  },
  search: "Buscar neste ficheiro",
  searchSubmit: "Buscar",
  record: (record, fileLines, barrier) =>
    `Rexistro ${record}${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Barreira" : ""}`,
  truncated:
    "Vista limitada pola lonxitude. Este rexistro é unha barreira; non se recortou o ficheiro.",
  invisible: "Ver os caracteres invisibles como códigos",
  invisibleCode: (code) => `[${code}]`,
  markBarrier: "Marcar como evento ou anexo",
  previous: "Anterior",
  next: "Seguinte",
  first: "Primeiro rexistro",
  last: "Último rexistro (incluído)",
  prepare: "Revisar o tramo continuo",
  cancel: "Cancelar a importación",
};

export const range: Messages["range"] = {
  title: "Confirma a interpretación",
  note: "Os nomes, teléfonos ou outros datos escritos dentro das mensaxes seguirán visibles se as compartes. Se a separación entre autor e corpo é incorrecta, cancela ou elixe outro tramo.",
  checks: {
    boundaries: "Comprobei onde comeza e onde remata cada mensaxe.",
    participants:
      "Comprobei os participantes e os alias. Non hai etiquetas indistinguibles.",
    warnings: "Revisei as advertencias e comprendo os límites do ficheiro.",
  },
  change: "Cambiar o tramo",
  accept: "Aceptar a interpretación e descartar o ficheiro",
};

export const draft: Messages["draft"] = {
  eyebrow: "Só ti · borrador sen gardar",
  title: "Elixe o que vas compartir",
  label: "Etiqueta privada do destinatario",
  placeholder: "Por exemplo, Redacción A",
  labelNote:
    "Usa unha etiqueta breve sen nomes reais. Nunca viaxa no ficheiro.",
  share: (position) => `Compartir a mensaxe ${position}`,
  count: (chosen, total) =>
    `Vas compartir ${chosen} de ${plural(total, {
      one: `${total} mensaxe`,
      other: `${total} mensaxes`,
    })}.`,
  discard: "Descartar o borrador",
  preview: "Ver como destinatario",
};
