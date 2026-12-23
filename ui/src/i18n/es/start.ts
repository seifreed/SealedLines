// Textos de las pantallas de entrada: inicio, almacén, expedientes y ejemplo.
import { listFor } from "../list";
import { pluralFor } from "../plural";

const plural = pluralFor("es");
const list = listFor("es");

/** Posiciones del guion del ejemplo, ya con sus dos cifras. */
interface DemoPositions {
  /** La que se entregó al principio. */
  delivered: string;
  /** La que el lector pide. */
  requested: string;
  /** Las que siguen privadas al terminar. */
  withheld: readonly string[];
}

export const home = {
  eyebrow: "Privacidad, posición a posición",
  title: "Da el contexto.{break}Conserva tu intimidad.",
  intro:
    "Comparte un tramo revisado y revela únicamente los mensajes que autorices. Todo sucede en este dispositivo.",
  source: {
    title: "Preparar una entrega",
    detail: "Importa, revisa y decide qué compartir.",
  },
  viewer: {
    title: "Comprobar una entrega",
    detail: "Conserva el recibo y pide contexto.",
  },
  demo: "Probar con una conversación ficticia",
  promise: "Sin cuentas, sincronización ni envío automático.",
} as const;

export const unlock = {
  eyebrow: "Almacén independiente de este modo",
  title: { existing: "Desbloquear almacén", fresh: "Crear almacén cifrado" },
  advice: (minChars: number, maxBytes: number) =>
    `Usa una frase larga y única: al menos ${minChars} caracteres y como máximo ${maxBytes} bytes. No hay recuperación remota. Las copias enviadas son legibles para quien las recibe.`,
  phrase: "Frase del almacén",
  confirmation: "Repite la frase",
  submit: { existing: "Desbloquear", fresh: "Crear almacén" },
} as const;

export const cases = {
  title: "Tus expedientes",
  import: "Importar conversación",
  open: {
    source: "Abrir petición",
    viewer: "Abrir entrega o ampliación",
  },
  scan: "Leer con la cámara",
  duress: "Frase de coacción",
  empty: "No hay expedientes en esta página.",
  previous: "Página anterior",
  next: "Página siguiente",
} as const;

export const demo = {
  eyebrow: "Ejemplo ficticio · solo en memoria",
  title: {
    decision: "La fuente decide sobre el contexto",
    reading: "Comprueba y pide contexto",
  },
  /** Qué ha pasado en cada etapa del ejemplo, con las posiciones de su guion. */
  stages: {
    delivered: ({ delivered }: DemoPositions) =>
      `Solo se ha compartido ${delivered}. ¿A qué se refiere «eso»?`,
    requested: ({ delivered, requested, withheld }: DemoPositions) =>
      `El ${delivered} ya está autorizado. Se propone añadir solo el ${requested}; ${plural(
        withheld.length,
        {
          one: `el ${list(withheld)} permanece privado`,
          other: `${list(withheld)} permanecen privados`,
        },
      )}.`,
    granted: ({ requested, withheld }: DemoPositions) =>
      `El mensaje ${requested} coincide con el recibo inicial. ${plural(
        withheld.length,
        {
          one: `La posición ${list(withheld)} sigue privada`,
          other: `Las posiciones ${list(withheld)} siguen privadas`,
        },
      )}.`,
  },
  reading: "Lectura del ejemplo",
  receipt: "Identificador del recibo: {id}",
  recipient: "Ver exactamente qué información conoce el destinatario",
  filesLabel: "Archivos conocidos por el destinatario",
  filesNote:
    "Estos son los archivos completos del ejemplo que conoce el destinatario, incluida su petición local. Los huecos son posiciones del recibo e incluyen relleno: no revelan cuántos mensajes tiene el tramo ni dónde empieza. No incluyen nombres ni fechas de cabecera. Los cuerpos visibles pueden identificar a personas.",
  file: (number: number) => `Archivo ficticio ${number}`,
  request: (position: string) => `Pedir el anterior: ${position}`,
  deny: "Denegar sin respuesta",
  approve: (position: string) => `Compartir solo el ${position}`,
  tampered: "Comprobar una copia modificada",
  otherReceipt: "Intentar continuar con otro recibo",
  backToReading: "Volver a la lectura válida",
  restart: "Reiniciar ejemplo",
  leave: "Salir del ejemplo",
} as const;
