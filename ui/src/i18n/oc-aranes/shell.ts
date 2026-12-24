// Carcasa en aranés: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Catalog } from "../messages";

export const app: Catalog["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · anar ar inici",
  taglines: {
    source: "Preparar un liurament",
    viewer: "Comprovar un liurament",
  },
  motto: "Compartís un messatge. Sauva era rèsta en privat.",
  zoomIn: "Ampliar ath {percent} %",
  zoomOut: "Tornar ath {percent} %",
  locked: "Blocat",
  unlocked: "Magasèm dubèrt",
  lock: "Blocar",
  leaveMode: "Gésser deth mòde",
  panic: "Esfaçament de panic",
  language: "Idiòma",
};

export const footer: Catalog["footer"] = {
  summary: "Abast e privacitat",
  scope:
    "SealedLines que compròve era coeréncia damb un tram signat locaument. Non ei cap un certificat d'autenticitat de WhatsApp ne ua pròva de veracitat o de validesa judiciau. Era prumèra clau que se cau comparar per un aute canau de confiança. Es uets que revèlen posicions e era mida deth tram; es còssi que pòden identificar persones.",
  limits:
    "Eth chifratge que protegís eth magasèm barrat. Non evite cap captures, còpies de memòria, reenviaments ne còpies de seguretat deth sistèma. Un liurament ja hèt non se pòt cap revocar. Es fichèrs que s'escambien manuaument per un canau trigat pes persones, o coma còdis d'ua pantalha entara camèra d'un aute aparelh, sense hilat.",
  status: "SealedLines · Sense connexion en execucion",
};

export const covered: Catalog["covered"] = {
  title: "Vista cubèrta",
  body: "Torna en aguesta hièstra entà contunhar. Eth magasèm que se blòque per inactivitat e per eveniments deth sistèma.",
  uncover: "Tornar en aguesta vista",
};

export const crash: Catalog["crash"] = {
  body: "Era pantalha qu'a deishat de foncionar. Es tues donades que seguissen protegides en magasèm. Recarga entà contunhar.",
  reload: "Recargar",
};

export const errors: Catalog["errors"] = {
  rejected:
    "Non s'a pogut completar era operacion. Torna a daurir eth magasèm.",
  locked: "Magasèm blocat. Torna a trigar eth mòde.",
  zoom: "Non s'a pogut cambiar era mida. Torna a sajar-ac.",
  copy: "Selecciona er identificador e còpia-lo damb eth clavièr.",
};

export const confirm: Catalog["confirm"] = {
  back: "Tornar",
  codes: "Mostrar coma còdis",
  accept: "Confirmar",
};

export const pager: Catalog["pager"] = {
  page: "Pagina {number}",
};

export const lines: Catalog["lines"] = {
  label: "Messatges",
  position: "Posicion {position}",
  private: "Messatge privat",
  alias: "Alias {alias}",
  added: "Nau",
  authorized: "Ja autorizat",
  sourceOnly: "Sonque tu",
};

export const exposure: Catalog["exposure"] = {
  label: "Rapòrt d'exposicion",
  title: "Informacion que demorarà compartida",
  total: "Messatges deth tram",
  shared: "Messatges compartits o reservats",
  private: "Messatges privats",
  kept: "Messatges sauvats en privat",
  percent: "{value} %",
  header:
    "Dera capçalèra deth fichèr originau non se compartís arren: ne dates ne nòms. Cada messatge que viatge sonque damb eth sòn alias e eth sòn tèxte.",
  note: "Qu'ei un compde de messatges, non cap ua mesura d'anonimat. Qu'includís çò autorizat abans e aguesta proposicion; non confirme cap era recepcion. Es nòms, dates e d'autes donades escrites laguens deth còs que se mantien.",
};

export const dialogs: Catalog["dialogs"] = {
  transcript: "Convèrsa exportada",
  exchange: "Fichèr SealedLines",
};

export const files: Catalog["files"] = {
  initial: "liurament",
  request: "peticion",
  grant: "ampliacion",
};
