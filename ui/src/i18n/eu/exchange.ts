// Intercambio sin archivos en euskera: códigos en pantalla y lectura con cámara.
import type { Catalog } from "../messages";

export const codes: Catalog["codes"] = {
  empty: "Ez dago erakusteko koderik.",
  kinds: {
    initial: "Lehen entrega",
    request: "Eskaera",
    grant: "Zabalkuntza",
  },
  eyebrow: "Fitxategirik gabeko trukea · {kind}",
  title: "Erakutsi kode hauek beste kamerari",
  instructions: {
    one: "Beste gailuan, aukeratu «Kamerarekin irakurri» eta zuzendu pantaila honetara. Kode bakarra da. Truke-fitxategiaren {bytes} byte berberak dituzte.",
    other:
      "Beste gailuan, aukeratu «Kamerarekin irakurri» eta zuzendu pantaila honetara. {count} kode dira, eta begiztan errepikatzen dira beste gailuak guztiak izan arte. Truke-fitxategiaren {bytes} byte berberak dituzte.",
  },
  position: "{current}. kodea (guztira {total})",
  manual: "Eskuzko aurrerapena, animaziorik gabe",
  previous: "Aurreko kodea",
  next: "Hurrengo kodea",
  warning:
    "Pantaila hau ikusten edo grabatzen duenak fitxategiarekin lortuko lukeen gauza bera eskuratzen du: baimendu duzuna, eta besterik ez. Egiaztatu nor duzun aurrean. Erakusteak ez du berresten irakurri direnik.",
  done: "Kodeak kendu",
};

export const scan: Catalog["scan"] = {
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
  progress: "Jasotako tramak: {received} / {total}",
  progressLabel: "Jasotako tramak",
  cancel: "Irakurketa bertan behera utzi",
  back: "Itzuli",
  file: {
    source: "Eskaera-fitxategi bat ireki",
    viewer: "Entrega- edo zabalkuntza-fitxategi bat ireki",
  },
};
