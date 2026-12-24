// Textos de los diálogos de protección: borrado de pánico y frase de coacción.

export const panic = {
  title: "Borrado de pánico",
  scope:
    "Vas a destruir los almacenes cifrados de este dispositivo: expedientes, claves de firma, peticiones y salidas pendientes. No hace falta la frase.",
  warning:
    "No se puede deshacer y no hay copia. Perderás la posibilidad de ampliar las entregas que ya hiciste. Los archivos que ya tienen otras personas no se borran.",
  aftermath:
    "Al terminar, la aplicación vuelve a la pantalla inicial sin ningún mensaje, como recién instalada. Es un borrado razonable, no forense: pueden quedar copias de seguridad, instantáneas del sistema o restos en el disco.",
  understood: "Entiendo que se borrará para siempre.",
  cancel: "Volver sin borrar",
  current: {
    source: "Borrar solo «Preparar una entrega»",
    viewer: "Borrar solo «Comprobar una entrega»",
  },
  all: "Borrar los dos almacenes",
} as const;

export const duress = {
  title: "Frase de coacción",
  purpose:
    "Es una segunda frase para cuando alguien te obligue a abrir la aplicación. Si la escribes al desbloquear este modo en lugar de la tuya, se destruyen los almacenes de los dos modos y se abre uno vacío, como en una instalación nueva.",
  warning:
    "No hay aviso ni marcha atrás: quien la escriba, también tú por error, lo borra todo. No protege frente a quien ya copió el almacén o conoce tu frase real.",
  secrecy:
    "La aplicación no indica si ya hay una guardada, para que tampoco lo sepa quien mire tu pantalla. Guardar otra sustituye la anterior. Vale solo para este modo.",
  current: "Tu frase actual de este almacén",
  phrase: "Frase de coacción (distinta de la tuya)",
  confirmation: "Repite la frase de coacción",
  cancel: "Volver",
  clear: "Quitar la frase de coacción",
  clearBody:
    "Si este modo tiene una frase de coacción, dejará de funcionar: escribirla al desbloquear ya no borrará nada. La aplicación no indica si había una.",
  save: "Guardar frase de coacción",
} as const;
