// Textos del intercambio sin archivos: códigos en pantalla y lectura con cámara.
import { pluralFor } from "../plural";

const plural = pluralFor("es");

export const codes = {
  empty: "No hay códigos que mostrar.",
  kinds: {
    initial: "Primera entrega",
    request: "Petición",
    grant: "Ampliación",
  },
  eyebrow: (kind: string) => `Intercambio sin archivos · ${kind}`,
  title: "Muestra estos códigos a la otra cámara",
  instructions: (total: number, bytes: number) =>
    `En el otro equipo, elige «Leer con la cámara» y apunta a esta pantalla. ${plural(
      total,
      {
        one: "Es un único código.",
        other: `Son ${total} códigos que se repiten en bucle hasta que el otro equipo los tenga todos.`,
      },
    )} Contienen los mismos ${bytes} bytes que el archivo de intercambio.`,
  position: (current: number, total: number) => `Código ${current} de ${total}`,
  manual: "Avance manual, sin animación",
  previous: "Código anterior",
  next: "Código siguiente",
  warning:
    "Quien vea o grabe esta pantalla obtiene lo mismo que con el archivo: lo que has autorizado y nada más. Comprueba quién tiene delante. Mostrarlos no confirma que se hayan leído.",
  done: "Retirar los códigos",
} as const;

export const scan = {
  eyebrow: "Intercambio sin archivos",
  title: "Leer con la cámara",
  failures: {
    denied:
      "No hay permiso para usar la cámara. Puedes concederlo en los ajustes del sistema o seguir con el intercambio por archivo.",
    missing:
      "No se ha encontrado ninguna cámara en este equipo. Sigue con el intercambio por archivo.",
    busy: "La cámara está ocupada o no responde. Cierra otras aplicaciones que la usen o sigue con el intercambio por archivo.",
    unavailable:
      "La cámara no está disponible en este equipo. Sigue con el intercambio por archivo.",
  },
  instructions:
    "Apunta la cámara a los códigos del otro equipo hasta completar la lectura. Las imágenes se analizan en este dispositivo y no se guardan. La cámara se cierra al terminar, al cancelar y al bloquear.",
  camera: "Vista de la cámara",
  opening: "Abriendo la cámara…",
  searching: "Buscando el primer código…",
  progress: (received: number, total: number) =>
    `Tramas recibidas: ${received} de ${total}`,
  progressLabel: "Tramas recibidas",
  cancel: "Cancelar la lectura",
  back: "Volver",
  file: {
    source: "Abrir un archivo de petición",
    viewer: "Abrir un archivo de entrega o ampliación",
  },
} as const;
