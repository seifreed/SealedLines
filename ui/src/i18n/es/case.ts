// Textos del expediente y de la revisión previa a una salida.
import { listFor } from "../list";
import { pluralFor } from "../plural";

const plural = pluralFor("es");
const list = listFor("es");

export const caseFile = {
  eyebrow: {
    source: "Solo tú · expediente de fuente",
    viewer: "Lectura vinculada al recibo",
  },
  untitled: "Entrega conservada",
  open: { source: "Abrir petición", viewer: "Abrir ampliación" },
  scan: "Leer con la cámara",
  checked: {
    summary: "Qué se ha comprobado",
    scope:
      "La firma vincula las posiciones visibles al tramo firmado por esta clave local. No acredita origen, autoría, fechas reales, veracidad ni autenticidad de WhatsApp.",
    identifier: "Identificador completo",
    channel:
      "Cotéjalo por otro canal de confianza. No se consulta ningún servicio.",
    copy: "Copiar identificador",
  },
  comparison: {
    label: "Estado del cotejo",
    results: {
      pendiente:
        "El mensaje coincide con el recibo. Falta cotejar el identificador con la fuente.",
      cotejado: "El identificador coincide con el que has introducido.",
      discrepancia:
        "Los identificadores no coinciden. Se han pausado las peticiones y ampliaciones.",
    },
    authorship:
      "Esto no acredita quién escribió el mensaje ni si el chat original estaba completo.",
    channel:
      "Compara el identificador completo por otro canal de confianza. Su igualdad no identifica por sí sola a una persona.",
    state: "Estado del cotejo: {state}",
    /** Nombre de cada resultado que da el núcleo. */
    states: {
      pendiente: "pendiente",
      cotejado: "cotejado",
      discrepancia: "discrepancia",
    },
    received: "Identificador recibido por otro canal",
    submit: "Cotejar",
  },
  reading: {
    source: "Solo tú: tramo completo",
    viewer: "Posiciones del tramo",
  },
  request: {
    message: (position: string) => `Mensaje ${position}`,
    ask: "Pedir este mensaje",
    title: (position: string) => `Pedir el mensaje ${position}`,
    body: "Se creará una petición sin texto, alias ni datos de contacto. Trasládala por tu cuenta a la fuente. «Confirmar» guarda un archivo; también puedes mostrarla como códigos a la cámara de la fuente.",
  },
  previous: {
    context: (position: string) => `Contexto de ${position}`,
    ask: "Pedir el anterior",
    title: (position: string) => `Pedir el anterior a ${position}`,
    body: "Se solicitará únicamente la posición contigua anterior. «Confirmar» guarda un archivo; también puedes mostrarla como códigos a la cámara de la fuente.",
    start: "Es el inicio del tramo.",
    visible: "El anterior ya es visible.",
  },
  authorized: {
    title: "Ya autorizado o reservado para exportar",
    count: (authorized: number, total: number) =>
      `${authorized} de ${plural(total, {
        one: `${total} posición`,
        other: `${total} posiciones`,
      })}. La escritura local no confirma recepción.`,
    label: "Acumulado autorizado",
    shareAgain: "Compartir con otra persona",
    shareAgainNote: "Creará otro expediente, clave y recibo.",
  },
  requests: {
    title: "Peticiones locales",
    /** Nombre de cada estado que da el núcleo. */
    states: {
      satisfecha: "satisfecha",
      pendiente: "pendiente",
      cancelada: "cancelada",
    },
    /** `state` es una entrada de `states`. */
    row: (position: string, state: string) => `Mensaje ${position} · ${state}`,
    cancel: "Cancelar petición",
    cancelBody:
      "Una respuesta no se incorporará hasta reactivar esta misma petición.",
    reactivate: "Reactivar petición",
    reactivateBody:
      "Se conserva el identificador original. Podrás volver a importar su respuesta.",
  },
  operations: {
    title: "Salidas de este dispositivo",
    empty: "No hay archivos propios que recuperar.",
    initial: {
      written: "Entrega inicial · Escrita localmente",
      pending: "Entrega inicial · Pendiente de reintento",
    },
    other: {
      written: (operation: string) =>
        `Operación ${operation} · Escrita localmente`,
      pending: (operation: string) =>
        `Operación ${operation} · Pendiente de reintento`,
    },
    retry: "Revisar y repetir exportación",
  },
  remove: "Eliminar expediente local",
  removeBody:
    "No se pueden retirar copias ya compartidas. Si eliminas el expediente de fuente, no podrás ampliarlo.",
} as const;

export const preview = {
  eyebrow: {
    delivery: "Resumen verificado · sin contenido hasta guardar",
    outgoing: "Revisión antes de compartir",
  },
  /** Las posiciones de una salida, enumeradas como pide el idioma. */
  positions: (positions: readonly string[]) => list(positions),
  title: {
    /** `positions` es la enumeración de `count` posiciones. */
    grant: (positions: string, count: number) =>
      `Compartir solo ${plural(count, { one: "el", other: "los" })} ${positions}`,
    delivery: "Conservar esta entrega",
    outgoing: "Lo que podrá leer",
  },
  summary: {
    /** Texto con huecos `{label}` y `{positions}`, según cuántas posiciones hay. */
    labelled: (count: number) =>
      `Destinatario previsto según tu etiqueta: {label}. ${plural(count, {
        one: "Posición",
        other: "Posiciones",
      })}: {positions}.`,
    plain: (positions: string, count: number) =>
      `${plural(count, { one: "Posición", other: "Posiciones" })}: ${positions}.`,
  },
  unproven:
    "Esta petición no prueba identidad. Comprueba quién te la ha enviado.",
  denied:
    "Ya habías denegado esta posición. La decisión anterior no la autoriza.",
  output: "Solo esta salida",
  cumulative: "Acumulado tras autorizar",
  bodies:
    "Los nombres y teléfonos escritos dentro del cuerpo se mantienen. Quien tenga el archivo podrá leerlo y reenviarlo. Envíalo por un canal privado y comprueba el destino.",
  confirmAll: "Confirmo que todo el tramo quedará visible.",
  cancel: "Cancelar y volver",
  deny: "Denegar sin respuesta",
  accept: {
    delivery: "Guardar y mostrar mensajes",
    outgoing: "Confirmar y elegir dónde guardar",
  },
  codes: "Mostrar como códigos",
} as const;
