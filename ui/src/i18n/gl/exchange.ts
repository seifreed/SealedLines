// Intercambio sin archivos en gallego: códigos en pantalla y lectura con cámara.
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("gl");

export const codes: Messages["codes"] = {
  empty: "Non hai códigos que amosar.",
  kinds: {
    initial: "Primeira entrega",
    request: "Petición",
    grant: "Ampliación",
  },
  eyebrow: (kind) => `Intercambio sen ficheiros · ${kind}`,
  title: "Amosa estes códigos á outra cámara",
  instructions: (total, bytes) =>
    `No outro equipo, elixe «Ler coa cámara» e apunta a esta pantalla. ${plural(
      total,
      {
        one: "É un único código.",
        other: `Son ${total} códigos que se repiten en bucle ata que o outro equipo os teña todos.`,
      },
    )} Conteñen os mesmos ${bytes} bytes ca o ficheiro de intercambio.`,
  position: (current, total) => `Código ${current} de ${total}`,
  manual: "Avance manual, sen animación",
  previous: "Código anterior",
  next: "Código seguinte",
  warning:
    "Quen vexa ou grave esta pantalla obtén o mesmo ca co ficheiro: o que autorizaches e nada máis. Comproba quen tes diante. Amosalos non confirma que se lesen.",
  done: "Retirar os códigos",
};

export const scan: Messages["scan"] = {
  eyebrow: "Intercambio sen ficheiros",
  title: "Ler coa cámara",
  failures: {
    denied:
      "Non hai permiso para usar a cámara. Podes concedelo nos axustes do sistema ou seguir co intercambio por ficheiro.",
    missing:
      "Non se atopou ningunha cámara neste equipo. Segue co intercambio por ficheiro.",
    busy: "A cámara está ocupada ou non responde. Pecha outras aplicacións que a usen ou segue co intercambio por ficheiro.",
    unavailable:
      "A cámara non está dispoñible neste equipo. Segue co intercambio por ficheiro.",
  },
  instructions:
    "Apunta a cámara aos códigos do outro equipo ata completar a lectura. As imaxes analízanse neste dispositivo e non se gardan. A cámara péchase ao rematar, ao cancelar e ao bloquear.",
  camera: "Vista da cámara",
  opening: "Abrindo a cámara…",
  searching: "Buscando o primeiro código…",
  progress: (received, total) => `Tramas recibidas: ${received} de ${total}`,
  progressLabel: "Tramas recibidas",
  cancel: "Cancelar a lectura",
  back: "Volver",
  file: {
    source: "Abrir un ficheiro de petición",
    viewer: "Abrir un ficheiro de entrega ou ampliación",
  },
};
