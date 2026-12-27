// Euskera. Mismas claves que el castellano (`es.mjs`) y la terminología de `ui/src/i18n/eu/`.

/** @import { Texts } from "./es.mjs" */

/** @type {Texts} */
const eu = {
  language: "Hizkuntza",
  noscript:
    "Orri honek JavaScript behar du hartu-agiria egiaztatzeko. Ez du sarea erabiltzen.",
  cannotRun:
    "Nabigatzaile honek ezin du egiaztatzailea exekutatu. Ireki fitxategi hau Firefox, Chrome, Edge edo Safariren bertsio berri batekin, edo egiaztatu hartu-agiria komando-lerroko egiaztatzailearekin.",
  title: "Egiaztatu SealedLines hartu-agiri bat",
  lead: "Egiaztatu hemen bidali dizuten fitxategia. Ez dago ezer instalatu beharrik.",
  offline:
    "Orri honek konexiorik gabe funtzionatzen du: fitxategia ez da zure gailutik ateratzen eta ez da inora bidaltzen.",
  unsupported:
    "Nabigatzaile honek ezin ditu hartu-agiriak egiaztatu. Ireki fitxategi hau Firefox, Chrome, Edge edo Safariren bertsio berri batekin.",
  step1: "Aukeratu fitxategia",
  step2: "Egiaztatu",
  step3: "Irakurri emaitza",
  initialLabel: "Jaso duzun fitxategia (.slines)",
  dropHint: "Hona arrastatu eta jaregin ere egin dezakezu.",
  chosen: "Aukeratutako fitxategia: {name}",
  chosenAmongSeveral:
    "Aukeratutako fitxategia: {name}. Hainbat fitxategi jaregin dituzu: hau bakarrik hartu da eta besteak ez dira irakurri.",
  moreSummary: "Zabalkuntza bat edo erkatzeko erreferentzia bat ere badut",
  moreHelp:
    "Geroago testuinguru gehiago eskatu bazenuen, gehitu bidali zenuen eskaera eta jaso zenuen zabalkuntza. Biak behar dira.",
  requestLabel: "Bidali zenuen eskaera (.slines)",
  grantLabel: "Jaso zenuen zabalkuntza (.slines)",
  expectedLabel:
    "Beste bide batetik eman zizuten hartu-agiriaren erreferentzia",
  expectedHelp:
    "Fitxategia bidali zizunak erreferentzia aurrez aurre edo beste kanal batetik esan edo erakutsi bazizun, idatzi hemen erkatzeko.",
  check: "Egiaztatu",
  checking: "Egiaztatzen…",
  reset: "Hasi berriro",
  noResult: "Oraindik ez duzu fitxategirik egiaztatu.",
  validTitle: "Baliozkoa",
  validText:
    "Sinadurak zuzenak dira eta erakusten dena bat dator, zehatz-mehatz, sinatu zenarekin.",
  invalidTitle: "Ez da baliozkoa",
  invalidText:
    "Fitxategiak ez du egiaztapena gainditzen. Ez fidatu haren edukiaz.",
  failedTitle: "Ezin izan da egiaztatu",
  failedText:
    "Egiaztapena ez da amaitu. Ez da hartu-agiriari buruzko emaitza bat.",
  noContent: "Ez da edukirik erakusten.",
  errorCode: "Kodea: {code}",
  errorFile: "Fitxategia: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["jaso duzun fitxategia", "eskaera", "zabalkuntza"],
  detailsTitle: "Hartu-agiriaren datuak",
  format: "Formatua",
  receiptId: "Hartu-agiriaren erreferentzia",
  comparison: "Erreferentziaren erkaketa",
  comparisonPending: "Egiteke: ez duzu erkatzeko erreferentziarik adierazi.",
  comparisonMatch: "Bat dator idatzi duzun erreferentziarekin.",
  signerTitle: "Nork sinatzen duen",
  signerText:
    "Fitxategiak bere gako publikoa dakar: sinadurak erakusten du dena hartu-agiri hau sortu zuenarengandik datorrela, ez pertsona hori nor den. Hori jakiteko, erkatu hartu-agiriaren erreferentzia pertsona horrek beste bide batetik ematen dizunarekin.",
  linesTitle: "Mezuak eta hutsuneak",
  revealedOne: "Mezu 1 agerian uzten da.",
  revealedMany: "{n} mezu agerian uzten dira.",
  privateOne: "Posizio 1 ez da agerian uzten.",
  privateMany: "{n} posizio ez dira agerian uzten.",
  showText: "Erakutsi agerian utzitako mezuak",
  hideText: "Ezkutatu agerian utzitako mezuak",
  position: "{n}. posizioa",
  revealed: "Agerian utzitako mezua",
  hiddenUntilShown: "Agerian utzitako mezua (testua ezkutatuta)",
  gapOne: "{from}. posizioa: agerian utzi gabe",
  gapMany: "{from}. posiziotik {to}.era: agerian utzi gabe",
  noticesTitle: "Zer esan nahi duen eta zer ez",
  scope:
    "Baliozkoa izateak esan nahi du fitxategia koherentea dela sinatu zenarekin. Ez da WhatsAppen benetakotasun-ziurtagiria: ez du egiaztatzen mezuak nork idatzi zituen, inoren nortasuna, datak, jatorria, ezta txata osorik dagoen ere.",
  gaps: "Hutsuneak bidaltzaileak agerian ez uztea erabaki duen mezuak dira. Ezin da jakin zer dioten.",
  padding:
    "2. formatua: posizio kopurua tamaina finko bat da, eta agerian utzi gabeko posizio bat mezurik gabeko betegarria izan daiteke. Ez du adierazten elkarrizketak zenbat mezu dituen.",
  errors: {
    E_USAGE:
      "Zabalkuntza bat egiaztatzeko bi fitxategiak behar dira: eskaera eta zabalkuntza.",
    E_READ: "Ezin izan da fitxategia irakurri. Aukeratu berriro.",
    E_SIZE: "Fitxategia hutsik dago edo handiegia da hartu-agiri bat izateko.",
    E_ENCODING: "Fitxategia ez da baliozko testua. Baliteke hondatuta egotea.",
    E_JSON:
      "Fitxategiak ez du hartu-agiri baten formatua. Baliteke hondatuta egotea.",
    E_SCHEMA:
      "Fitxategiak ez du SealedLines hartu-agiri baten egitura, edo orri honek ezagutzen ez duen bertsio batekoa da.",
    E_KIND:
      "Fitxategia ez da leku horretan espero den motakoa. Egiaztatu fitxategi bakoitza bere laukian jarri duzula.",
    E_KEY: "Fitxategiak dakarren gako publikoa ez da baliozkoa.",
    E_OUTER_SIGNATURE:
      "Entregaren sinadura ez da zuzena: fitxategia aldatu egin da edo hondatuta dago.",
    E_RECEIPT_SIGNATURE:
      "Hartu-agiriaren sinadura ez da zuzena: fitxategia aldatu egin da edo hondatuta dago.",
    E_PROFILE: "Sinatutako edukiak ez ditu formatuaren arauak betetzen.",
    E_RECEIPT_ID:
      "Adierazitako erreferentzia ez dagokio barruan duen hartu-agiriari.",
    E_SD_JWT:
      "Agerian utzitakoa ez dator bat sinatutakoarekin: fitxategia aldatu egin da.",
    E_DISCLOSURE:
      "Agerian utzitako mezu bat ez da baliozkoa edo errepikatuta dago.",
    E_POSITION:
      "Adierazitako posizioak ez datoz bat agerian utzitakoekin, edo eskaerak lehendik agerian zegoen posizio bat eskatzen du.",
    E_CHAIN: "Eskaera edo zabalkuntza beste hartu-agiri batena da.",
    E_REQUEST_MISMATCH: "Zabalkuntzak ez dio eskaera horri erantzuten.",
    E_RECEIPT_MISMATCH:
      "Hartu-agiriaren erreferentzia ez dator bat idatzi duzunarekin. Baliteke espero zenuen hartu-agiria ez izatea.",
    E_SCHEMAS_UNAVAILABLE: "Orri hau osatu gabe dago. Deskargatu berriro.",
    E_DEPENDENCIES: "Orri hau osatu gabe dago. Deskargatu berriro.",
    E_INTERNAL: "Ustekabeko akats bat gertatu da orrian.",
  },
};

export default eu;
