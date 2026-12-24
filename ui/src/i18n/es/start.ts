// Textos de las pantallas de entrada: inicio, almacén, expedientes y ejemplo.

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
  advice:
    "Usa una frase larga y única: al menos {minChars} caracteres y como máximo {maxBytes} bytes. No hay recuperación remota. Las copias enviadas son legibles para quien las recibe.",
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
  // Conversación sintética del ejemplo: la interfaz la redacta y el núcleo
  // solo pone el guion.
  conversation: {
    label: "Ejemplo ficticio",
    otherLabel: "Otro destinatario ficticio",
    first: "La cita es el martes.",
    second: "Voy a denunciar el vertido.",
    third: "Si haces eso, no vuelvas mañana.",
  },
  eyebrow: "Ejemplo ficticio · solo en memoria",
  title: {
    decision: "La fuente decide sobre el contexto",
    reading: "Comprueba y pide contexto",
  },
  /** Qué ha pasado en cada etapa del ejemplo, con las posiciones de su guion. */
  stages: {
    delivered: "Solo se ha compartido {delivered}. ¿A qué se refiere «eso»?",
    requested: {
      one: "El {delivered} ya está autorizado. Se propone añadir solo el {requested}; el {withheld} permanece privado.",
      other:
        "El {delivered} ya está autorizado. Se propone añadir solo el {requested}; {withheld} permanecen privados.",
    },
    granted: {
      one: "El mensaje {requested} coincide con el recibo inicial. La posición {withheld} sigue privada.",
      other:
        "El mensaje {requested} coincide con el recibo inicial. Las posiciones {withheld} siguen privadas.",
    },
  },
  reading: "Lectura del ejemplo",
  receipt: "Identificador del recibo: {id}",
  recipient: "Ver exactamente qué información conoce el destinatario",
  filesLabel: "Archivos conocidos por el destinatario",
  filesNote:
    "Estos son los archivos completos del ejemplo que conoce el destinatario, incluida su petición local. Los huecos son posiciones del recibo e incluyen relleno: no revelan cuántos mensajes tiene el tramo ni dónde empieza. No incluyen nombres ni fechas de cabecera. Los cuerpos visibles pueden identificar a personas.",
  file: "Archivo ficticio {number}",
  request: "Pedir el anterior: {position}",
  deny: "Denegar sin respuesta",
  approve: "Compartir solo el {position}",
  tampered: "Comprobar una copia modificada",
  otherReceipt: "Intentar continuar con otro recibo",
  backToReading: "Volver a la lectura válida",
  restart: "Reiniciar ejemplo",
  leave: "Salir del ejemplo",
} as const;
