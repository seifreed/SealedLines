// Textos de la carcasa: cabecera, pie, cubierta, avisos y piezas compartidas.

export const app = {
  /** Marca: la segunda mitad lleva otro color. No se traduce. */
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · ir al inicio",
  taglines: {
    source: "Preparar una entrega",
    viewer: "Comprobar una entrega",
  },
  motto: "Comparte un mensaje. Conserva el resto en privado.",
  zoomIn: (percent: number) => `Ampliar al ${percent} %`,
  zoomOut: (percent: number) => `Volver al ${percent} %`,
  locked: "Bloqueado",
  unlocked: "Almacén abierto",
  lock: "Bloquear",
  leaveMode: "Salir del modo",
  panic: "Borrado de pánico",
  language: "Idioma",
} as const;

export const footer = {
  summary: "Alcance y privacidad",
  scope:
    "SealedLines comprueba coherencia con un tramo firmado localmente. No es un certificado de autenticidad de WhatsApp ni una prueba de veracidad o validez judicial. La primera clave debe cotejarse por otro canal de confianza. Los huecos revelan posiciones y tamaño del tramo; los cuerpos pueden identificar a personas.",
  limits:
    "El cifrado protege el almacén cerrado. No evita capturas, copias de memoria, reenvíos ni copias de seguridad del sistema. Una entrega previa no puede revocarse. Los archivos se intercambian manualmente por un canal elegido por las personas, o como códigos de una pantalla a la cámara de otro equipo, sin red.",
  status: "SealedLines · Sin conexión en ejecución",
} as const;

export const covered = {
  title: "Vista cubierta",
  body: "Vuelve a esta ventana para continuar. El almacén se bloquea por inactividad y por eventos del sistema.",
  uncover: "Volver a esta vista",
} as const;

export const crash = {
  body: "La pantalla ha dejado de funcionar. Tus datos siguen protegidos en el almacén. Recarga para continuar.",
  reload: "Recargar",
} as const;

/** Fallos que la interfaz pinta por su cuenta, sin texto del núcleo. */
export const errors = {
  rejected: "No se pudo completar la operación. Vuelve a abrir el almacén.",
  locked: "Almacén bloqueado. Vuelve a elegir el modo.",
  zoom: "No se pudo cambiar el tamaño. Vuelve a intentarlo.",
  copy: "Selecciona el identificador y cópialo con el teclado.",
} as const;

export const confirm = {
  back: "Volver",
  codes: "Mostrar como códigos",
  accept: "Confirmar",
} as const;

export const pager = {
  page: (number: number) => `Página ${number}`,
} as const;

export const lines = {
  label: "Mensajes",
  position: (position: number) => `Posición ${position}`,
  private: "Mensaje privado",
  alias: (alias: string) => `Alias ${alias}`,
  added: "Nuevo",
  authorized: "Ya autorizado",
  sourceOnly: "Solo tú",
} as const;

export const exposure = {
  label: "Informe de exposición",
  title: "Información que quedará compartida",
  total: "Mensajes del tramo",
  shared: "Mensajes compartidos o reservados",
  private: "Mensajes privados",
  kept: "Mensajes conservados en privado",
  percent: (value: string) => `${value} %`,
  dates: "Fechas de cabecera compartidas",
  names: "Nombres originales de cabecera compartidos",
  note: "Es un recuento de mensajes, no una medida de anonimato. Incluye lo autorizado antes y esta propuesta; no confirma recepción. Los nombres, fechas y otros datos escritos dentro del cuerpo se mantienen.",
} as const;
