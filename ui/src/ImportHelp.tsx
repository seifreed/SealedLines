import type { ImportProfile } from "./ipc/types";

/** Qué ha pasado, dicho sin jerga, para cada código estable del importador. */
const REASONS: Record<string, string> = {
  IMP_INPUT:
    "Ese archivo no se puede abrir como conversación. Puede que sea una carpeta, un archivo comprimido o un tipo de archivo distinto.",
  IMP_ENCODING:
    "El archivo no contiene texto que podamos leer. Puede que se haya abierto y guardado con otro programa después de exportarlo.",
  IMP_HEADER:
    "No reconocemos este archivo como una conversación exportada de WhatsApp. Sus líneas no empiezan con la fecha, la hora y el nombre como en una exportación.",
  IMP_JSON:
    "No reconocemos este archivo como un chat exportado de Telegram. Tiene que ser el archivo result.json de un solo chat, no de toda la cuenta.",
  IMP_SIZE:
    "El archivo ocupa más de 10 MB. No hemos leído solo una parte: no se ha leído nada.",
  IMP_COUNT:
    "La conversación tiene más de 50 000 mensajes. No hemos leído solo una parte: no se ha leído nada.",
};

export const hasImportHelp = (code: string | null | undefined) =>
  !!code && code in REASONS;

export const SOURCES: Record<ImportProfile, string> = {
  android: "WhatsApp (formato de Android)",
  ios: "WhatsApp (formato de iPhone)",
  telegram: "Telegram Desktop",
};

export function ImportHelp({ code }: { code: string }) {
  return (
    <section className="import-help" aria-labelledby="import-help-title">
      <h2 id="import-help-title">No hemos podido leer este archivo</h2>
      <p>{REASONS[code]}</p>
      <h3>Qué archivo esperábamos</h3>
      <p>
        El archivo de texto (termina en .txt) que crea WhatsApp con «Exportar
        chat», o el archivo result.json que crea Telegram Desktop al exportar un
        chat. Si WhatsApp te ha dado un archivo comprimido (.zip), ábrelo
        primero y elige el .txt que hay dentro.
      </p>
      <h3>Cómo exportar el chat desde WhatsApp</h3>
      <ol>
        <li>Abre el chat en tu teléfono.</li>
        <li>
          En Android, toca los tres puntos, después «Más» y «Exportar chat». En
          iPhone, toca el nombre del contacto o del grupo y baja hasta «Exportar
          chat».
        </li>
        <li>
          Cuando pregunte, elige la opción sin archivos multimedia: solo hace
          falta el texto.
        </li>
        <li>
          Guarda el archivo en este ordenador y vuelve a pulsar «Importar
          conversación».
        </li>
      </ol>
      <h3>Cómo exportar el chat desde Telegram Desktop</h3>
      <ol>
        <li>
          Abre el chat, pulsa los tres puntos y elige «Exportar historial del
          chat».
        </li>
        <li>
          Desmarca fotos, vídeos y demás archivos y elige el formato «JSON».
        </li>
        <li>Elige aquí el archivo result.json de la carpeta que se crea.</li>
      </ol>
      <p>
        <strong>No se ha guardado nada.</strong> Tu archivo sigue donde estaba,
        sin cambios, y la aplicación no conserva ninguna copia.
      </p>
    </section>
  );
}
