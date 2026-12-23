// Carcasa en aranés: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Messages } from "../messages";

export const app: Messages["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · anar ar inici",
  taglines: {
    source: "Preparar un liurament",
    viewer: "Comprovar un liurament",
  },
  motto: "Compartís un messatge. Sauva era rèsta en privat.",
  zoomIn: (percent) => `Ampliar ath ${percent} %`,
  zoomOut: (percent) => `Tornar ath ${percent} %`,
  locked: "Blocat",
  unlocked: "Magasèm dubèrt",
  lock: "Blocar",
  leaveMode: "Gésser deth mòde",
  panic: "Esfaçament de panic",
  language: "Idiòma",
};

export const footer: Messages["footer"] = {
  summary: "Abast e privacitat",
  scope:
    "SealedLines que compròve era coeréncia damb un tram signat locaument. Non ei cap un certificat d'autenticitat de WhatsApp ne ua pròva de veracitat o de validesa judiciau. Era prumèra clau que se cau comparar per un aute canau de confiança. Es uets que revèlen posicions e era mida deth tram; es còssi que pòden identificar persones.",
  limits:
    "Eth chifratge que protegís eth magasèm barrat. Non evite cap captures, còpies de memòria, reenviaments ne còpies de seguretat deth sistèma. Un liurament ja hèt non se pòt cap revocar. Es fichèrs que s'escambien manuaument per un canau trigat pes persones, o coma còdis d'ua pantalha entara camèra d'un aute aparelh, sense hilat.",
  status: "SealedLines · Sense connexion en execucion",
};

export const covered: Messages["covered"] = {
  title: "Vista cubèrta",
  body: "Torna en aguesta hièstra entà contunhar. Eth magasèm que se blòque per inactivitat e per eveniments deth sistèma.",
  uncover: "Tornar en aguesta vista",
};

export const crash: Messages["crash"] = {
  body: "Era pantalha qu'a deishat de foncionar. Es tues donades que seguissen protegides en magasèm. Recarga entà contunhar.",
  reload: "Recargar",
};

export const errors: Messages["errors"] = {
  rejected:
    "Non s'a pogut completar era operacion. Torna a daurir eth magasèm.",
  locked: "Magasèm blocat. Torna a trigar eth mòde.",
  zoom: "Non s'a pogut cambiar era mida. Torna a sajar-ac.",
  copy: "Selecciona er identificador e còpia-lo damb eth clavièr.",
};

export const confirm: Messages["confirm"] = {
  back: "Tornar",
  codes: "Mostrar coma còdis",
  accept: "Confirmar",
};

export const pager: Messages["pager"] = {
  page: (number) => `Pagina ${number}`,
};

export const lines: Messages["lines"] = {
  label: "Messatges",
  position: (position) => `Posicion ${position}`,
  private: "Messatge privat",
  alias: (alias) => `Alias ${alias}`,
  added: "Nau",
  authorized: "Ja autorizat",
  sourceOnly: "Sonque tu",
};

export const exposure: Messages["exposure"] = {
  label: "Rapòrt d'exposicion",
  title: "Informacion que demorarà compartida",
  total: "Messatges deth tram",
  shared: "Messatges compartits o reservats",
  private: "Messatges privats",
  kept: "Messatges sauvats en privat",
  percent: (value) => `${value} %`,
  dates: "Dates de capçalèra compartides",
  names: "Nòms originaus de capçalèra compartits",
  note: "Qu'ei un compde de messatges, non cap ua mesura d'anonimat. Qu'includís çò autorizat abans e aguesta proposicion; non confirme cap era recepcion. Es nòms, dates e d'autes donades escrites laguens deth còs que se mantien.",
};
