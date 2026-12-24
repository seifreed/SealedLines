// Carcasa en euskera: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Catalog } from "../messages";

export const app: Catalog["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · hasierara joan",
  taglines: {
    source: "Entrega bat prestatu",
    viewer: "Entrega bat egiaztatu",
  },
  motto: "Partekatu mezu bat. Gorde gainerakoa pribatuan.",
  zoomIn: "Handitu % {percent}era",
  zoomOut: "Itzuli % {percent}era",
  locked: "Blokeatuta",
  unlocked: "Biltegia irekita",
  lock: "Blokeatu",
  leaveMode: "Modutik irten",
  panic: "Izu-ezabaketa",
  language: "Hizkuntza",
};

export const footer: Catalog["footer"] = {
  summary: "Irismena eta pribatutasuna",
  scope:
    "SealedLinesek lokalki sinatutako tarte batekiko koherentzia egiaztatzen du. Ez da WhatsAppen benetakotasun-ziurtagiria, ezta egiazkotasunaren edo baliozkotasun judizialaren froga ere. Lehen gakoa konfiantzazko beste kanal baten bidez erkatu behar da. Hutsuneek tartearen posizioak eta tamaina agerian uzten dituzte; mezuen gorputzek pertsonak identifika ditzakete.",
  limits:
    "Zifratzeak biltegi itxia babesten du. Ez ditu eragozten pantaila-argazkiak, memoriaren kopiak, birbidalketak, ezta sistemaren babeskopiak ere. Aurretik egindako entrega bat ezin da baliogabetu. Fitxategiak eskuz trukatzen dira, pertsonek aukeratutako kanal baten bidez, edo kode gisa, pantaila batetik beste gailu baten kamerara, sarerik gabe.",
  status: "SealedLines · Konexiorik gabe exekuzioan",
};

export const covered: Catalog["covered"] = {
  title: "Ikuspegia estalita",
  body: "Itzuli leiho honetara jarraitzeko. Biltegia blokeatu egiten da jarduerarik ezean eta sistemaren gertaeren ondorioz.",
  uncover: "Itzuli ikuspegi honetara",
};

export const crash: Catalog["crash"] = {
  body: "Pantailak funtzionatzeari utzi dio. Zure datuek babestuta jarraitzen dute biltegian. Kargatu berriro jarraitzeko.",
  reload: "Berriro kargatu",
};

export const errors: Catalog["errors"] = {
  rejected: "Ezin izan da eragiketa osatu. Ireki berriro biltegia.",
  locked: "Biltegia blokeatuta. Aukeratu berriro modua.",
  zoom: "Ezin izan da tamaina aldatu. Saiatu berriro.",
  copy: "Hautatu identifikatzailea eta kopiatu teklatuarekin.",
};

export const confirm: Catalog["confirm"] = {
  back: "Itzuli",
  codes: "Kode gisa erakutsi",
  accept: "Berretsi",
};

export const pager: Catalog["pager"] = {
  page: "{number}. orrialdea",
};

export const lines: Catalog["lines"] = {
  label: "Mezuak",
  position: "{position}. posizioa",
  private: "Mezu pribatua",
  alias: "{alias} ezizena",
  added: "Berria",
  authorized: "Lehendik baimenduta",
  sourceOnly: "Zuk bakarrik",
};

export const exposure: Catalog["exposure"] = {
  label: "Esposizio-txostena",
  title: "Partekatuta geratuko den informazioa",
  total: "Tarteko mezuak",
  shared: "Partekatutako edo erreserbatutako mezuak",
  private: "Mezu pribatuak",
  kept: "Pribatuan gordetako mezuak",
  percent: "% {value}",
  header:
    "Jatorrizko fitxategiaren goiburutik ez da ezer partekatzen: ez datarik, ez izenik. Mezu bakoitza bere aliasarekin eta testuarekin soilik bidaiatzen da.",
  note: "Mezuen zenbaketa bat da, ez anonimotasunaren neurri bat. Lehendik baimendutakoa eta proposamen hau hartzen ditu barnean; ez du jaso izana berresten. Gorputzaren barruan idatzitako izenak, datak eta bestelako datuak bere horretan geratzen dira.",
};

export const dialogs: Catalog["dialogs"] = {
  transcript: "Esportatutako elkarrizketa",
  exchange: "SealedLines fitxategia",
};

export const files: Catalog["files"] = {
  initial: "entrega",
  request: "eskaera",
  grant: "zabalkuntza",
};
