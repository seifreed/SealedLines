// Pantallas de entrada en aranés: inicio, almacén, expedientes y ejemplo.
import type { Catalog } from "../messages";

export const home: Catalog["home"] = {
  eyebrow: "Privacitat, posicion a posicion",
  title: "Balha eth contèxte.{break}Sauva era tua intimitat.",
  intro:
    "Compartís un tram revisat e revèla sonque es messatges qu'autorizes. Tot que se passe en aguest dispositiu.",
  source: {
    title: "Preparar un liurament",
    detail: "Impòrta, revisa e decidís qué compartir.",
  },
  viewer: {
    title: "Comprovar un liurament",
    detail: "Sauva eth recebut e demana contèxte.",
  },
  demo: "Sajar damb ua convèrsa fictícia",
  promise: "Sense compdes, sincronizacion ne enviament automatic.",
};

export const unlock: Catalog["unlock"] = {
  eyebrow: "Magasèm independent d'aguest mòde",
  title: {
    existing: "Desblocar eth magasèm",
    fresh: "Crear un magasèm chifrat",
  },
  advice:
    "Tie ua frasa longa e unica: aumens {minChars} caractèrs e coma maxim {maxBytes} bytes. Non i a cap de recuperacion remòta. Es còpies enviades que son legibles entà qui les recep.",
  phrase: "Frasa d'accès deth magasèm",
  confirmation: "Repetís era frasa",
  submit: { existing: "Desblocar", fresh: "Crear eth magasèm" },
};

export const cases: Catalog["cases"] = {
  title: "Es tòns expedients",
  import: "Importar ua convèrsa",
  open: {
    source: "Daurir ua peticion",
    viewer: "Daurir un liurament o ua ampliacion",
  },
  scan: "Liéger damb era camèra",
  duress: "Frasa de coaccion",
  empty: "Non i a cap d'expedient en aguesta pagina.",
  previous: "Pagina anteriora",
  next: "Pagina següenta",
};

export const demo: Catalog["demo"] = {
  conversation: {
    label: "Exemple fictiu",
    otherLabel: "Un aute destinatari fictiu",
    first: "Era cita ei dimars.",
    second: "Vau a denonciar er abocament.",
    third: "Se hès aquerò, non tornes deman.",
  },
  eyebrow: "Exemple fictiu · sonque en memòria",
  title: {
    decision: "Era hònt que decidís sus eth contèxte",
    reading: "Compròva e demana contèxte",
  },
  stages: {
    delivered:
      "Sonque s'a compartit eth {delivered}. A qué se referís «aquerò»?",
    requested: {
      one: "Eth {delivered} ja ei autorizat. Que se prepause d'ahíger sonque eth {requested}; eth {withheld} que demore privat.",
      other:
        "Eth {delivered} ja ei autorizat. Que se prepause d'ahíger sonque eth {requested}; es {withheld} que demoren privats.",
    },
    granted: {
      one: "Eth messatge {requested} que coincidís damb eth recebut iniciau. Era posicion {withheld} que seguís privada.",
      other:
        "Eth messatge {requested} que coincidís damb eth recebut iniciau. Es posicions {withheld} que seguissen privades.",
    },
  },
  reading: "Lectura der exemple",
  receipt: "Identificador deth recebut: {id}",
  recipient: "Veir exactaments quina informacion coneish eth destinatari",
  filesLabel: "Fichèrs coneishuts peth destinatari",
  filesNote:
    "Aguesti que son es fichèrs complets der exemple que coneish eth destinatari, damb era sua peticion locau. Es uets que son posicions deth recebut e qu'includissen farciment: non revèlen guaires messatges a eth tram ne a on comence. Non includissen cap nòms ne dates de capçalèra. Es còssi visibles que pòden identificar persones.",
  file: "Fichèr fictiu {number}",
  request: "Demanar er anterior: {position}",
  deny: "Denegar sense responsa",
  approve: "Compartir sonque eth {position}",
  tampered: "Comprovar ua còpia modificada",
  otherReceipt: "Sajar de contunhar damb un aute recebut",
  backToReading: "Tornar ara lectura valida",
  restart: "Reiniciar er exemple",
  leave: "Gésser der exemple",
};
