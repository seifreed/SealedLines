// Textos de la importación: ayuda de lectura, revisión, tramo y borrador.
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("es");
// Los millares se separan con un espacio, no con un punto.
const numbers = numbersFor("es", " ");

/** Límites del importador que citan los textos, tal como los envía el núcleo. */
interface ImportLimits {
  /** Tamaño máximo del archivo, en bytes. */
  maxBytes: number;
  /** Número máximo de registros. */
  maxRecords: number;
}

export const importHelp = {
  title: "No hemos podido leer este archivo",
  /** Qué ha pasado, dicho sin jerga, para cada motivo que da el núcleo. */
  reasons: {
    input: () =>
      "Ese archivo no se puede abrir como conversación. Puede que sea una carpeta, un archivo comprimido o un tipo de archivo distinto.",
    encoding: () =>
      "El archivo no contiene texto que podamos leer. Puede que se haya abierto y guardado con otro programa después de exportarlo.",
    header: () =>
      "No reconocemos este archivo como una conversación exportada de WhatsApp. Sus líneas no empiezan con la fecha, la hora y el nombre como en una exportación.",
    json: () =>
      "No reconocemos este archivo como un chat exportado de Telegram. Tiene que ser el archivo result.json de un solo chat, no de toda la cuenta.",
    size: ({ maxBytes }: ImportLimits) =>
      `El archivo ocupa más de ${numbers.megabytes(maxBytes)} MB. No hemos leído solo una parte: no se ha leído nada.`,
    count: ({ maxRecords }: ImportLimits) =>
      `La conversación tiene más de ${numbers.integer(maxRecords)} mensajes. No hemos leído solo una parte: no se ha leído nada.`,
  },
  expectedTitle: "Qué archivo esperábamos",
  expected:
    "El archivo de texto (termina en .txt) que crea WhatsApp con «Exportar chat», o el archivo result.json que crea Telegram Desktop al exportar un chat. Si WhatsApp te ha dado un archivo comprimido (.zip), ábrelo primero y elige el .txt que hay dentro.",
  whatsappTitle: "Cómo exportar el chat desde WhatsApp",
  whatsapp: [
    "Abre el chat en tu teléfono.",
    "En Android, toca los tres puntos, después «Más» y «Exportar chat». En iPhone, toca el nombre del contacto o del grupo y baja hasta «Exportar chat».",
    "Cuando pregunte, elige la opción sin archivos multimedia: solo hace falta el texto.",
    "Guarda el archivo en este ordenador y vuelve a pulsar «Importar conversación».",
  ],
  telegramTitle: "Cómo exportar el chat desde Telegram Desktop",
  telegram: [
    "Abre el chat, pulsa los tres puntos y elige «Exportar historial del chat».",
    "Desmarca fotos, vídeos y demás archivos y elige el formato «JSON».",
    "Elige aquí el archivo result.json de la carpeta que se crea.",
  ],
  untouched:
    "<strong>No se ha guardado nada.</strong> Tu archivo sigue donde estaba, sin cambios, y la aplicación no conserva ninguna copia.",
} as const;

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `línea ${first}` : `líneas ${first}–${last}`;

export const review = {
  eyebrow: "Solo tú · revisión del archivo en memoria",
  title: "Revisa antes de fijar el tramo",
  sources: {
    android: "WhatsApp (formato de Android)",
    ios: "WhatsApp (formato de iPhone)",
    telegram: "Telegram Desktop",
  },
  summary: (total: number, source: string) =>
    `${plural(total, {
      one: `${total} registro`,
      other: `${total} registros`,
    })} · origen: ${source}. Los eventos y adjuntos son barreras. No se pueden saltar.`,
  dateQuestion: {
    title: "¿Cómo están escritas las fechas de este archivo?",
    body: (first: number, second: number) =>
      `En el archivo aparece la fecha «${first}/${second}» y nada en él permite saber qué número es el día. No lo adivinamos: elígelo tú.`,
    option: (day: number, month: number) => `Día ${day} del mes ${month}`,
    pending: "Hasta que elijas no se puede revisar ningún tramo.",
  },
  dateOrder: {
    day_month:
      "Las fechas se leen como día/mes/año: el propio archivo lo demuestra.",
    month_day:
      "Las fechas se leen como mes/día/año: el propio archivo lo demuestra.",
    year_first: "Las fechas se leen como año, mes y día.",
  },
  search: "Buscar en este archivo",
  searchSubmit: "Buscar",
  /** Título de un registro; `fileLines` es nulo si el origen no tiene líneas. */
  record: (
    record: number,
    fileLines: readonly [number, number] | null,
    barrier: boolean,
  ) =>
    `Registro ${record}${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Barrera" : ""}`,
  truncated:
    "Vista limitada por longitud. Este registro es una barrera; no se ha recortado el archivo.",
  invisible: "Ver caracteres invisibles como códigos",
  /** Cómo se escribe, dentro del texto, el código de un carácter invisible. */
  invisibleCode: (code: string) => `[${code}]`,
  markBarrier: "Marcar como evento o adjunto",
  previous: "Anterior",
  next: "Siguiente",
  first: "Primer registro",
  last: "Último registro (incluido)",
  prepare: "Revisar tramo continuo",
  cancel: "Cancelar importación",
} as const;

export const range = {
  title: "Confirma la interpretación",
  note: "Los nombres, teléfonos u otros datos escritos dentro de los mensajes seguirán visibles si los compartes. Si la separación entre autor y cuerpo es incorrecta, cancela o elige otro tramo.",
  /** Una comprobación por cada confirmación que exige el núcleo. */
  checks: {
    boundaries: "He comprobado dónde comienza y termina cada mensaje.",
    participants:
      "He comprobado participantes y alias. No hay etiquetas indistinguibles.",
    warnings:
      "He revisado las advertencias y comprendo los límites del archivo.",
  },
  change: "Cambiar tramo",
  accept: "Aceptar interpretación y descartar el archivo",
} as const;

export const draft = {
  eyebrow: "Solo tú · borrador sin guardar",
  title: "Elige lo que vas a compartir",
  label: "Etiqueta privada del destinatario",
  placeholder: "Por ejemplo, Redacción A",
  labelNote:
    "Usa una etiqueta breve sin nombres reales. Nunca viaja en el archivo.",
  share: (position: string) => `Compartir mensaje ${position}`,
  count: (chosen: number, total: number) =>
    `Vas a compartir ${chosen} de ${plural(total, {
      one: `${total} mensaje`,
      other: `${total} mensajes`,
    })}.`,
  discard: "Descartar borrador",
  preview: "Ver como destinatario",
} as const;
