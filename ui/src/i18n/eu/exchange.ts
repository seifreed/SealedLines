// Intercambio sin archivos en euskera: códigos en pantalla y lectura con cámara.
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("eu");

export const codes: Messages["codes"] = {
  empty: "Ez dago erakusteko koderik.",
  kinds: {
    initial: "Lehen entrega",
    request: "Eskaera",
    grant: "Zabalkuntza",
  },
  eyebrow: (kind) => `Fitxategirik gabeko trukea · ${kind}`,
  title: "Erakutsi kode hauek beste kamerari",
  instructions: (total, bytes) =>
    `Beste gailuan, aukeratu «Kamerarekin irakurri» eta zuzendu pantaila honetara. ${plural(
      total,
      {
        one: "Kode bakarra da.",
        other: `${total} kode dira, eta begiztan errepikatzen dira beste gailuak guztiak izan arte.`,
      },
    )} Truke-fitxategiaren ${bytes} byte berberak dituzte.`,
  position: (current, total) => `${current}. kodea (guztira ${total})`,
  manual: "Eskuzko aurrerapena, animaziorik gabe",
  previous: "Aurreko kodea",
  next: "Hurrengo kodea",
  warning:
    "Pantaila hau ikusten edo grabatzen duenak fitxategiarekin lortuko lukeen gauza bera eskuratzen du: baimendu duzuna, eta besterik ez. Egiaztatu nor duzun aurrean. Erakusteak ez du berresten irakurri direnik.",
  done: "Kodeak kendu",
};

export const scan: Messages["scan"] = {
  eyebrow: "Fitxategirik gabeko trukea",
  title: "Kamerarekin irakurri",
  failures: {
    denied:
      "Ez dago kamera erabiltzeko baimenik. Sistemaren ezarpenetan eman dezakezu, edo fitxategi bidezko trukearekin jarraitu.",
    missing:
      "Ez da kamerarik aurkitu gailu honetan. Jarraitu fitxategi bidezko trukearekin.",
    busy: "Kamera lanpetuta dago edo ez du erantzuten. Itxi kamera darabilten beste aplikazioak edo jarraitu fitxategi bidezko trukearekin.",
    unavailable:
      "Kamera ez dago erabilgarri gailu honetan. Jarraitu fitxategi bidezko trukearekin.",
  },
  instructions:
    "Zuzendu kamera beste gailuko kodeetara irakurketa osatu arte. Irudiak gailu honetan aztertzen dira eta ez dira gordetzen. Kamera itxi egiten da amaitzean, bertan behera uztean eta blokeatzean.",
  camera: "Kameraren ikuspegia",
  opening: "Kamera irekitzen…",
  searching: "Lehen kodearen bila…",
  progress: (received, total) => `Jasotako tramak: ${received} / ${total}`,
  progressLabel: "Jasotako tramak",
  cancel: "Irakurketa bertan behera utzi",
  back: "Itzuli",
  file: {
    source: "Eskaera-fitxategi bat ireki",
    viewer: "Entrega- edo zabalkuntza-fitxategi bat ireki",
  },
};
