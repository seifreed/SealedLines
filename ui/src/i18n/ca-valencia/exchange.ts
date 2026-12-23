// Intercambio sin archivos en valenciano: códigos en pantalla y lectura con cámara.
import type { Catalog } from "../messages";

export const codes: Catalog["codes"] = {
  empty: "No hi ha codis per a mostrar.",
  kinds: {
    initial: "Primer lliurament",
    request: "Petició",
    grant: "Ampliació",
  },
  eyebrow: "Intercanvi sense fitxers · {kind}",
  title: "Mostra estos codis a l'altra càmera",
  instructions: {
    one: "A l'altre equip, tria «Llig amb la càmera» i apunta a esta pantalla. És un únic codi. Contenen els mateixos {bytes} bytes que el fitxer d'intercanvi.",
    other:
      "A l'altre equip, tria «Llig amb la càmera» i apunta a esta pantalla. Són {count} codis que es repetixen en bucle fins que l'altre equip els tinga tots. Contenen els mateixos {bytes} bytes que el fitxer d'intercanvi.",
  },
  position: "Codi {current} de {total}",
  manual: "Avanç manual, sense animació",
  previous: "Codi anterior",
  next: "Codi següent",
  warning:
    "Qui veja o grave esta pantalla obté el mateix que amb el fitxer: el que has autoritzat i res més. Comprova qui tens davant. Mostrar-los no confirma que s'hagen llegit.",
  done: "Retira els codis",
};

export const scan: Catalog["scan"] = {
  eyebrow: "Intercanvi sense fitxers",
  title: "Llig amb la càmera",
  failures: {
    denied:
      "No hi ha permís per a utilitzar la càmera. El pots concedir a la configuració del sistema o continuar amb l'intercanvi per fitxer.",
    missing:
      "No s'ha trobat cap càmera en este equip. Continua amb l'intercanvi per fitxer.",
    busy: "La càmera està ocupada o no respon. Tanca altres aplicacions que la utilitzen o continua amb l'intercanvi per fitxer.",
    unavailable:
      "La càmera no està disponible en este equip. Continua amb l'intercanvi per fitxer.",
  },
  instructions:
    "Apunta la càmera als codis de l'altre equip fins que la lectura s'haja completat. Les imatges s'analitzen en este dispositiu i no es guarden. La càmera es tanca en acabar, en cancel·lar i en bloquejar.",
  camera: "Vista de la càmera",
  opening: "S'està obrint la càmera…",
  searching: "S'està buscant el primer codi…",
  progress: "Trames rebudes: {received} de {total}",
  progressLabel: "Trames rebudes",
  cancel: "Cancel·la la lectura",
  back: "Torna",
  file: {
    source: "Obri un fitxer de petició",
    viewer: "Obri un fitxer de lliurament o d'ampliació",
  },
};
