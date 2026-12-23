// Carcasa en euskera: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Messages } from "../messages";

export const app: Messages["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · hasierara joan",
  taglines: {
    source: "Entrega bat prestatu",
    viewer: "Entrega bat egiaztatu",
  },
  motto: "Partekatu mezu bat. Gorde gainerakoa pribatuan.",
  zoomIn: (percent) => `Handitu % ${percent}era`,
  zoomOut: (percent) => `Itzuli % ${percent}era`,
  locked: "Blokeatuta",
  unlocked: "Biltegia irekita",
  lock: "Blokeatu",
  leaveMode: "Modutik irten",
  panic: "Izu-ezabaketa",
  language: "Hizkuntza",
};

export const footer: Messages["footer"] = {
  summary: "Irismena eta pribatutasuna",
  scope:
    "SealedLinesek lokalki sinatutako tarte batekiko koherentzia egiaztatzen du. Ez da WhatsAppen benetakotasun-ziurtagiria, ezta egiazkotasunaren edo baliozkotasun judizialaren froga ere. Lehen gakoa konfiantzazko beste kanal baten bidez erkatu behar da. Hutsuneek tartearen posizioak eta tamaina agerian uzten dituzte; mezuen gorputzek pertsonak identifika ditzakete.",
  limits:
    "Zifratzeak biltegi itxia babesten du. Ez ditu eragozten pantaila-argazkiak, memoriaren kopiak, birbidalketak, ezta sistemaren babeskopiak ere. Aurretik egindako entrega bat ezin da baliogabetu. Fitxategiak eskuz trukatzen dira, pertsonek aukeratutako kanal baten bidez, edo kode gisa, pantaila batetik beste gailu baten kamerara, sarerik gabe.",
  status: "SealedLines · Konexiorik gabe exekuzioan",
};

export const covered: Messages["covered"] = {
  title: "Ikuspegia estalita",
  body: "Itzuli leiho honetara jarraitzeko. Biltegia blokeatu egiten da jarduerarik ezean eta sistemaren gertaeren ondorioz.",
  uncover: "Itzuli ikuspegi honetara",
};

export const crash: Messages["crash"] = {
  body: "Pantailak funtzionatzeari utzi dio. Zure datuek babestuta jarraitzen dute biltegian. Kargatu berriro jarraitzeko.",
  reload: "Berriro kargatu",
};

export const errors: Messages["errors"] = {
  rejected: "Ezin izan da eragiketa osatu. Ireki berriro biltegia.",
  locked: "Biltegia blokeatuta. Aukeratu berriro modua.",
  zoom: "Ezin izan da tamaina aldatu. Saiatu berriro.",
  copy: "Hautatu identifikatzailea eta kopiatu teklatuarekin.",
};

export const confirm: Messages["confirm"] = {
  back: "Itzuli",
  codes: "Kode gisa erakutsi",
  accept: "Berretsi",
};

export const pager: Messages["pager"] = {
  page: (number) => `${number}. orrialdea`,
};

export const lines: Messages["lines"] = {
  label: "Mezuak",
  position: (position) => `${position}. posizioa`,
  private: "Mezu pribatua",
  alias: (alias) => `${alias} ezizena`,
  added: "Berria",
  authorized: "Lehendik baimenduta",
  sourceOnly: "Zuk bakarrik",
};

export const exposure: Messages["exposure"] = {
  label: "Esposizio-txostena",
  title: "Partekatuta geratuko den informazioa",
  total: "Tarteko mezuak",
  shared: "Partekatutako edo erreserbatutako mezuak",
  private: "Mezu pribatuak",
  kept: "Pribatuan gordetako mezuak",
  percent: (value) => `% ${value}`,
  dates: "Partekatutako goiburuko datak",
  names: "Partekatutako goiburuko jatorrizko izenak",
  note: "Mezuen zenbaketa bat da, ez anonimotasunaren neurri bat. Lehendik baimendutakoa eta proposamen hau hartzen ditu barnean; ez du jaso izana berresten. Gorputzaren barruan idatzitako izenak, datak eta bestelako datuak bere horretan geratzen dira.",
};
