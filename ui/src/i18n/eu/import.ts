// Importación en euskera: ayuda de lectura, revisión, tramo y borrador.
import type { Messages } from "../messages";
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("eu");
const numbers = numbersFor("eu", ".");

export const importHelp: Messages["importHelp"] = {
  title: "Ezin izan dugu fitxategi hau irakurri",
  reasons: {
    input: () =>
      "Fitxategi hori ezin da elkarrizketa gisa ireki. Baliteke karpeta bat, fitxategi konprimatu bat edo beste mota bateko fitxategi bat izatea.",
    encoding: () =>
      "Fitxategiak ez du irakur dezakegun testurik. Baliteke esportatu ondoren beste programa batekin ireki eta gorde izana.",
    header: () =>
      "Ez dugu fitxategi hau WhatsAppetik esportatutako elkarrizketa gisa ezagutzen. Haren lerroak ez dira data, ordu eta izenarekin hasten, esportazio batean bezala.",
    json: () =>
      "Ez dugu fitxategi hau Telegrametik esportatutako txat gisa ezagutzen. Txat bakar baten result.json fitxategia izan behar du, ez kontu osoarena.",
    size: ({ maxBytes }) =>
      `Fitxategiak ${numbers.megabytes(maxBytes)} MB baino gehiago ditu. Ez dugu zati bat bakarrik irakurri: ez da ezer irakurri.`,
    count: ({ maxRecords }) =>
      `Elkarrizketak ${numbers.integer(maxRecords)} mezu baino gehiago ditu. Ez dugu zati bat bakarrik irakurri: ez da ezer irakurri.`,
  },
  expectedTitle: "Zer fitxategi espero genuen",
  expected:
    "WhatsAppek «Esportatu txata» aukerarekin sortzen duen testu-fitxategia (.txt amaiera duena), edo Telegram Desktopek txat bat esportatzean sortzen duen result.json fitxategia. WhatsAppek fitxategi konprimatu bat (.zip) eman badizu, ireki lehenik eta aukeratu barruan dagoen .txt fitxategia.",
  whatsappTitle: "Nola esportatu txata WhatsAppetik",
  whatsapp: [
    "Ireki txata zure telefonoan.",
    "Androiden, sakatu hiru puntuak, ondoren «Gehiago» eta «Esportatu txata». iPhonen, sakatu kontaktuaren edo taldearen izena eta jaitsi «Esportatu txata» aukeraraino.",
    "Galdetzen duenean, aukeratu multimedia-fitxategirik gabeko aukera: testua baino ez da behar.",
    "Gorde fitxategia ordenagailu honetan eta sakatu berriro «Elkarrizketa inportatu».",
  ],
  telegramTitle: "Nola esportatu txata Telegram Desktopetik",
  telegram: [
    "Ireki txata, sakatu hiru puntuak eta aukeratu «Esportatu txataren historia».",
    "Kendu marka argazkiei, bideoei eta gainerako fitxategiei, eta aukeratu «JSON» formatua.",
    "Aukeratu hemen sortzen den karpetako result.json fitxategia.",
  ],
  untouched:
    "<strong>Ez da ezer gorde.</strong> Zure fitxategiak zegoen lekuan jarraitzen du, aldaketarik gabe, eta aplikazioak ez du kopiarik gordetzen.",
};

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `${first}. lerroa` : `${first}–${last} lerroak`;

export const review: Messages["review"] = {
  eyebrow: "Zuk bakarrik · memoriako fitxategiaren berrikuspena",
  title: "Berrikusi tartea finkatu aurretik",
  sources: {
    android: "WhatsApp (Androideko formatua)",
    ios: "WhatsApp (iPhoneko formatua)",
    telegram: "Telegram Desktop",
  },
  summary: (total, source) =>
    `${plural(total, {
      one: `Erregistro ${total}`,
      other: `${total} erregistro`,
    })} · jatorria: ${source}. Gertaerak eta eranskinak hesiak dira. Ezin dira saltatu.`,
  dateQuestion: {
    title: "Nola daude idatzita fitxategi honetako datak?",
    body: (first, second) =>
      `Fitxategian «${first}/${second}» data ageri da, eta bertan ezerk ez du adierazten zein zenbaki den eguna. Ez dugu asmatzen: aukeratu zuk.`,
    option: (day, month) => `${month}. hilabeteko ${day}. eguna`,
    pending: "Aukeratu arte ezin da tarterik berrikusi.",
  },
  dateOrder: {
    day_month:
      "Datak egun/hilabete/urte gisa irakurtzen dira: fitxategiak berak erakusten du.",
    month_day:
      "Datak hilabete/egun/urte gisa irakurtzen dira: fitxategiak berak erakusten du.",
    year_first: "Datak urte, hilabete eta egun gisa irakurtzen dira.",
  },
  search: "Bilatu fitxategi honetan",
  searchSubmit: "Bilatu",
  record: (record, fileLines, barrier) =>
    `${record}. erregistroa${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Hesia" : ""}`,
  truncated:
    "Ikuspegia luzeragatik mugatuta. Erregistro hau hesi bat da; fitxategia ez da moztu.",
  invisible: "Ikusi karaktere ikusezinak kode gisa",
  invisibleCode: (code) => `[${code}]`,
  markBarrier: "Markatu gertaera edo eranskin gisa",
  previous: "Aurrekoa",
  next: "Hurrengoa",
  first: "Lehen erregistroa",
  last: "Azken erregistroa (barne)",
  prepare: "Tarte jarraitua berrikusi",
  cancel: "Inportazioa bertan behera utzi",
};

export const range: Messages["range"] = {
  title: "Berretsi interpretazioa",
  note: "Mezuen barruan idatzitako izenek, telefonoek edo bestelako datuek ikusgai jarraituko dute partekatzen badituzu. Egilearen eta gorputzaren arteko bereizketa okerra bada, utzi bertan behera edo aukeratu beste tarte bat.",
  checks: {
    boundaries: "Egiaztatu dut mezu bakoitza non hasten eta amaitzen den.",
    participants:
      "Egiaztatu ditut parte-hartzaileak eta ezizenak. Ez dago bereizi ezin den etiketarik.",
    warnings: "Oharrak berrikusi ditut eta fitxategiaren mugak ulertzen ditut.",
  },
  change: "Tartea aldatu",
  accept: "Interpretazioa onartu eta fitxategia baztertu",
};

export const draft: Messages["draft"] = {
  eyebrow: "Zuk bakarrik · gorde gabeko zirriborroa",
  title: "Aukeratu zer partekatuko duzun",
  label: "Hartzailearen etiketa pribatua",
  placeholder: "Adibidez, A erredakzioa",
  labelNote:
    "Erabili etiketa labur bat, benetako izenik gabe. Ez da inoiz fitxategian bidaiatzen.",
  share: (position) => `${position}. mezua partekatu`,
  count: (chosen, total) =>
    `Partekatzeko aukeratuak: ${chosen}. Guztira: ${plural(total, {
      one: `mezu ${total}`,
      other: `${total} mezu`,
    })}.`,
  discard: "Zirriborroa baztertu",
  preview: "Hartzaile gisa ikusi",
};
