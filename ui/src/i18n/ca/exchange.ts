// Intercambio sin archivos en catalán: códigos en pantalla y lectura con cámara.
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("ca");

export const codes: Messages["codes"] = {
  empty: "No hi ha codis per mostrar.",
  kinds: {
    initial: "Primer lliurament",
    request: "Petició",
    grant: "Ampliació",
  },
  eyebrow: (kind) => `Intercanvi sense fitxers · ${kind}`,
  title: "Mostra aquests codis a l'altra càmera",
  instructions: (total, bytes) =>
    `A l'altre equip, tria «Llegeix amb la càmera» i apunta a aquesta pantalla. ${plural(
      total,
      {
        one: "És un únic codi.",
        other: `Són ${total} codis que es repeteixen en bucle fins que l'altre equip els tingui tots.`,
      },
    )} Contenen els mateixos ${bytes} bytes que el fitxer d'intercanvi.`,
  position: (current, total) => `Codi ${current} de ${total}`,
  manual: "Avanç manual, sense animació",
  previous: "Codi anterior",
  next: "Codi següent",
  warning:
    "Qui vegi o gravi aquesta pantalla obté el mateix que amb el fitxer: el que has autoritzat i res més. Comprova qui tens al davant. Mostrar-los no confirma que s'hagin llegit.",
  done: "Retira els codis",
};

export const scan: Messages["scan"] = {
  eyebrow: "Intercanvi sense fitxers",
  title: "Llegeix amb la càmera",
  failures: {
    denied:
      "No hi ha permís per fer servir la càmera. El pots concedir a la configuració del sistema o continuar amb l'intercanvi per fitxer.",
    missing:
      "No s'ha trobat cap càmera en aquest equip. Continua amb l'intercanvi per fitxer.",
    busy: "La càmera està ocupada o no respon. Tanca altres aplicacions que la facin servir o continua amb l'intercanvi per fitxer.",
    unavailable:
      "La càmera no està disponible en aquest equip. Continua amb l'intercanvi per fitxer.",
  },
  instructions:
    "Apunta la càmera als codis de l'altre equip fins que la lectura s'hagi completat. Les imatges s'analitzen en aquest dispositiu i no es desen. La càmera es tanca en acabar, en cancel·lar i en bloquejar.",
  camera: "Vista de la càmera",
  opening: "S'està obrint la càmera…",
  searching: "S'està buscant el primer codi…",
  progress: (received, total) => `Trames rebudes: ${received} de ${total}`,
  progressLabel: "Trames rebudes",
  cancel: "Cancel·la la lectura",
  back: "Torna",
  file: {
    source: "Obre un fitxer de petició",
    viewer: "Obre un fitxer de lliurament o d'ampliació",
  },
};
