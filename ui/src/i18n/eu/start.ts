// Pantallas de entrada en euskera: inicio, almacén, expedientes y ejemplo.
import type { Catalog } from "../messages";

export const home: Catalog["home"] = {
  eyebrow: "Pribatutasuna, posizioz posizio",
  title: "Eman testuingurua.{break}Gorde zure intimitatea.",
  intro:
    "Partekatu berrikusitako tarte bat eta erakutsi baimentzen dituzun mezuak soilik. Dena gailu honetan gertatzen da.",
  source: {
    title: "Entrega bat prestatu",
    detail: "Inportatu, berrikusi eta erabaki zer partekatu.",
  },
  viewer: {
    title: "Entrega bat egiaztatu",
    detail: "Gorde hartu-agiria eta eskatu testuingurua.",
  },
  demo: "Probatu fikziozko elkarrizketa batekin",
  promise: "Konturik, sinkronizaziorik eta bidalketa automatikorik gabe.",
};

export const unlock: Catalog["unlock"] = {
  eyebrow: "Modu honen biltegi independentea",
  title: { existing: "Biltegia desblokeatu", fresh: "Biltegi zifratua sortu" },
  advice:
    "Erabili pasaesaldi luze eta bakar bat: gutxienez {minChars} karaktere eta gehienez {maxBytes} byte. Ez dago urruneko berreskuratzerik. Bidalitako kopiak jasotzen dituenak irakur ditzake.",
  phrase: "Biltegiaren pasaesaldia",
  confirmation: "Errepikatu pasaesaldia",
  submit: { existing: "Desblokeatu", fresh: "Biltegia sortu" },
};

export const cases: Catalog["cases"] = {
  title: "Zure espedienteak",
  import: "Elkarrizketa inportatu",
  open: {
    source: "Eskaera ireki",
    viewer: "Entrega edo zabalkuntza ireki",
  },
  scan: "Kamerarekin irakurri",
  duress: "Hertsapen-esaldia",
  empty: "Ez dago espedienterik orrialde honetan.",
  previous: "Aurreko orrialdea",
  next: "Hurrengo orrialdea",
};

export const demo: Catalog["demo"] = {
  conversation: {
    label: "Fikziozko adibidea",
    otherLabel: "Fikziozko beste hartzaile bat",
    first: "Hitzordua asteartean da.",
    second: "Isurketa salatuko dut.",
    third: "Hori egiten baduzu, bihar ez itzuli.",
  },
  eyebrow: "Fikziozko adibidea · memorian soilik",
  title: {
    decision: "Iturriak erabakitzen du testuinguruari buruz",
    reading: "Egiaztatu eta eskatu testuingurua",
  },
  stages: {
    delivered:
      "{delivered} baino ez da partekatu. Zeri egiten dio erreferentzia «horrek»?",
    requested: {
      one: "{delivered} lehendik baimenduta dago. {requested} soilik gehitzea proposatzen da; {withheld} posizioak pribatu jarraitzen du.",
      other:
        "{delivered} lehendik baimenduta dago. {requested} soilik gehitzea proposatzen da; {withheld} posizioek pribatu jarraitzen dute.",
    },
    granted: {
      one: "{requested} mezua bat dator hasierako hartu-agiriarekin. {withheld} posizioak pribatu jarraitzen du.",
      other:
        "{requested} mezua bat dator hasierako hartu-agiriarekin. {withheld} posizioek pribatu jarraitzen dute.",
    },
  },
  reading: "Adibidearen irakurketa",
  receipt: "Hartu-agiriaren identifikatzailea: {id}",
  recipient: "Ikusi zehazki zer informazio ezagutzen duen hartzaileak",
  filesLabel: "Hartzaileak ezagutzen dituen fitxategiak",
  filesNote:
    "Hauek dira hartzaileak ezagutzen dituen adibideko fitxategi osoak, bere eskaera lokala barne. Hutsuneak hartu-agiriaren posizioak dira eta betegarria dute: ez dute agerian uzten tarteak zenbat mezu dituen, ezta non hasten den ere. Ez dute goiburuko izenik, ezta datarik ere. Ageriko gorputzek pertsonak identifika ditzakete.",
  file: "{number}. fikziozko fitxategia",
  request: "Aurrekoa eskatu: {position}",
  deny: "Ukatu erantzunik gabe",
  approve: "{position} soilik partekatu",
  tampered: "Aldatutako kopia bat egiaztatu",
  otherReceipt: "Beste hartu-agiri batekin jarraitzen saiatu",
  backToReading: "Itzuli baliozko irakurketara",
  restart: "Adibidea berrabiarazi",
  leave: "Adibidetik irten",
};
