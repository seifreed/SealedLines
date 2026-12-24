// Expediente y revisión previa a una salida, en euskera.
import type { Catalog } from "../messages";

export const caseFile: Catalog["caseFile"] = {
  eyebrow: {
    source: "Zuk bakarrik · iturriaren espedientea",
    viewer: "Hartu-agiriari lotutako irakurketa",
  },
  untitled: "Gordetako entrega",
  open: { source: "Eskaera ireki", viewer: "Zabalkuntza ireki" },
  scan: "Kamerarekin irakurri",
  checked: {
    summary: "Zer egiaztatu den",
    scope:
      "Sinadurak ageriko posizioak gako lokal honek sinatutako tarteari lotzen dizkio. Ez du egiaztatzen jatorria, egiletza, benetako datak, egiazkotasuna, ezta WhatsAppen benetakotasuna ere.",
    identifier: "Identifikatzaile osoa",
    channel:
      "Erkatu konfiantzazko beste kanal baten bidez. Ez da inolako zerbitzurik kontsultatzen.",
    copy: "Identifikatzailea kopiatu",
    copied: "Identifikatzailea kopiatu da.",
  },
  comparison: {
    label: "Erkaketaren egoera",
    results: {
      pendiente:
        "Mezua bat dator hartu-agiriarekin. Identifikatzailea iturriarekin erkatzea falta da.",
      cotejado: "Identifikatzailea bat dator sartu duzunarekin.",
      discrepancia:
        "Identifikatzaileak ez datoz bat. Eskaerak eta zabalkuntzak eten egin dira.",
    },
    authorship:
      "Honek ez du egiaztatzen mezua nork idatzi zuen, ezta jatorrizko txata osorik zegoen ere.",
    channel:
      "Erkatu identifikatzaile osoa konfiantzazko beste kanal baten bidez. Berdinak izateak ez du, berez, pertsona bat identifikatzen.",
    state: "Erkaketaren egoera: {state}",
    states: {
      pendiente: "zain",
      cotejado: "erkatuta",
      discrepancia: "desadostasuna",
    },
    received: "Beste kanal batetik jasotako identifikatzailea",
    submit: "Erkatu",
  },
  reading: {
    source: "Zuk bakarrik: tarte osoa",
    viewer: "Tartearen posizioak",
  },
  request: {
    message: "{position}. mezua",
    ask: "Mezu hau eskatu",
    title: "{position}. mezua eskatu",
    body: "Eskaera bat sortuko da, testurik, ezizenik eta harremanetarako daturik gabe. Helarazi zuk zeuk iturriari. «Berretsi» sakatuta fitxategi bat gordetzen da; kode gisa ere erakuts diezaiokezu iturriaren kamerari.",
  },
  previous: {
    context: "{position} posizioaren testuingurua",
    ask: "Aurrekoa eskatu",
    title: "{position} posizioaren aurrekoa eskatu",
    body: "Aurreko alboko posizioa soilik eskatuko da. «Berretsi» sakatuta fitxategi bat gordetzen da; kode gisa ere erakuts diezaiokezu iturriaren kamerari.",
    start: "Tartearen hasiera da.",
    visible: "Aurrekoa dagoeneko ikusgai dago.",
  },
  authorized: {
    title: "Lehendik baimenduta edo esportatzeko erreserbatuta",
    count: {
      one: "Baimenduta: {authorized}. Guztira: posizio {count}. Idazketa lokalak ez du jaso izana berresten.",
      other:
        "Baimenduta: {authorized}. Guztira: {count} posizio. Idazketa lokalak ez du jaso izana berresten.",
    },
    label: "Baimendutako metatua",
    shareAgain: "Beste pertsona batekin partekatu",
    shareAgainNote: "Beste espediente, gako eta hartu-agiri bat sortuko du.",
  },
  requests: {
    title: "Eskaera lokalak",
    states: {
      satisfecha: "beteta",
      pendiente: "zain",
      cancelada: "bertan behera utzita",
    },
    row: "{position}. mezua · {state}",
    cancel: "Eskaera bertan behera utzi",
    cancelBody:
      "Erantzun bat ez da txertatuko eskaera hau bera berraktibatu arte.",
    reactivate: "Eskaera berraktibatu",
    reactivateBody:
      "Jatorrizko identifikatzaileari eusten zaio. Haren erantzuna berriro inportatu ahal izango duzu.",
  },
  operations: {
    title: "Gailu honen irteerak",
    empty: "Ez dago berreskuratzeko fitxategi propiorik.",
    initial: {
      written: "Hasierako entrega · Lokalki idatzita",
      pending: "Hasierako entrega · Berriro saiatzeko zain",
    },
    other: {
      written: "{operation} eragiketa · Lokalki idatzita",
      pending: "{operation} eragiketa · Berriro saiatzeko zain",
    },
    retry: "Berrikusi eta errepikatu esportazioa",
  },
  remove: "Espediente lokala ezabatu",
  removeBody:
    "Ezin dira kendu dagoeneko partekatutako kopiak. Iturriaren espedientea ezabatzen baduzu, ezingo duzu zabaldu.",
};

export const preview: Catalog["preview"] = {
  eyebrow: {
    delivery: "Egiaztatutako laburpena · edukirik ez gorde arte",
    outgoing: "Partekatu aurreko berrikuspena",
  },
  title: {
    grant: { other: "{positions} soilik partekatu" },
    delivery: "Entrega hau gorde",
    outgoing: "Irakurri ahal izango duena",
  },
  summary: {
    labelled: {
      one: "Aurreikusitako hartzailea, zure etiketaren arabera: {label}. Posizioa: {positions}.",
      other:
        "Aurreikusitako hartzailea, zure etiketaren arabera: {label}. Posizioak: {positions}.",
    },
    plain: { one: "Posizioa: {positions}.", other: "Posizioak: {positions}." },
  },
  unproven:
    "Eskaera honek ez du nortasunik frogatzen. Egiaztatu nork bidali dizun.",
  denied:
    "Posizio hau lehendik ukatua zenuen. Aurreko erabakiak ez du baimentzen.",
  output: "Irteera hau soilik",
  cumulative: "Metatua, baimendu ondoren",
  bodies:
    "Gorputzaren barruan idatzitako izenak eta telefonoak bere horretan geratzen dira. Fitxategia duenak irakurri eta birbidali ahal izango du. Bidali kanal pribatu baten bidez eta egiaztatu helmuga.",
  confirmAll: "Berresten dut tarte osoa ikusgai geratuko dela.",
  cancel: "Utzi eta itzuli",
  deny: "Ukatu erantzunik gabe",
  accept: {
    delivery: "Gorde eta mezuak erakutsi",
    outgoing: "Berretsi eta aukeratu non gorde",
  },
  codes: "Kode gisa erakutsi",
};
