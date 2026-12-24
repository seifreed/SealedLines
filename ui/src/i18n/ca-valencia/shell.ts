// Carcasa en valenciano: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Catalog } from "../messages";

export const app: Catalog["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · ves a l'inici",
  taglines: {
    source: "Preparar un lliurament",
    viewer: "Comprovar un lliurament",
  },
  motto: "Compartix un missatge. Conserva la resta en privat.",
  zoomIn: "Amplia al {percent} %",
  zoomOut: "Torna al {percent} %",
  locked: "Bloquejat",
  unlocked: "Magatzem obert",
  lock: "Bloqueja",
  leaveMode: "Ix del mode",
  panic: "Esborrament de pànic",
  language: "Llengua",
};

export const footer: Catalog["footer"] = {
  summary: "Abast i privadesa",
  scope:
    "SealedLines comprova la coherència amb un tram signat localment. No és un certificat d'autenticitat de WhatsApp ni una prova de veracitat o de validesa judicial. La primera clau s'ha d'acarar per un altre canal de confiança. Els buits revelen posicions i la grandària del tram; els cossos poden identificar persones.",
  limits:
    "El xifratge protegix el magatzem tancat. No evita captures, còpies de memòria, reenviaments ni còpies de seguretat del sistema. Un lliurament ja fet no es pot revocar. Els fitxers s'intercanvien manualment per un canal que trien les persones, o com a codis d'una pantalla a la càmera d'un altre equip, sense xarxa.",
  status: "SealedLines · Sense connexió en execució",
};

export const covered: Catalog["covered"] = {
  title: "Vista coberta",
  body: "Torna a esta finestra per a continuar. El magatzem es bloqueja per inactivitat i per esdeveniments del sistema.",
  uncover: "Torna a esta vista",
};

export const crash: Catalog["crash"] = {
  body: "La pantalla ha deixat de funcionar. Les teues dades continuen protegides al magatzem. Torna a carregar per a continuar.",
  reload: "Torna a carregar",
};

export const errors: Catalog["errors"] = {
  rejected: "No s'ha pogut completar l'operació. Torna a obrir el magatzem.",
  locked: "Magatzem bloquejat. Torna a triar el mode.",
  zoom: "No s'ha pogut canviar la grandària. Torna-ho a provar.",
  copy: "Selecciona l'identificador i copia'l amb el teclat.",
};

export const confirm: Catalog["confirm"] = {
  back: "Torna",
  codes: "Mostra com a codis",
  accept: "Confirma",
};

export const pager: Catalog["pager"] = {
  page: "Pàgina {number}",
};

export const lines: Catalog["lines"] = {
  label: "Missatges",
  position: "Posició {position}",
  private: "Missatge privat",
  alias: "Àlies {alias}",
  added: "Nou",
  authorized: "Ja autoritzat",
  sourceOnly: "Només tu",
};

export const exposure: Catalog["exposure"] = {
  label: "Informe d'exposició",
  title: "Informació que quedarà compartida",
  total: "Missatges del tram",
  shared: "Missatges compartits o reservats",
  private: "Missatges privats",
  kept: "Missatges conservats en privat",
  percent: "{value} %",
  header:
    "De la capçalera del fitxer original no es compartix res: ni dates ni noms. Cada missatge viatja només amb el seu àlies i el seu text.",
  note: "És un recompte de missatges, no una mesura d'anonimat. Inclou el que s'havia autoritzat abans i esta proposta; no confirma la recepció. Els noms, les dates i altres dades escrites dins del cos es mantenen.",
};

export const dialogs: Catalog["dialogs"] = {
  transcript: "Conversa exportada",
  exchange: "Fitxer SealedLines",
};

export const files: Catalog["files"] = {
  initial: "lliurament",
  request: "peticio",
  grant: "ampliacio",
};
