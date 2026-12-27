// Pantallas de entrada en valenciano: inicio, almacén, expedientes y ejemplo.
import type { Catalog } from "../messages";

export const home: Catalog["home"] = {
  eyebrow: "Privadesa, posició a posició",
  title: "Dona el context.{break}Conserva la teua intimitat.",
  intro:
    "Compartix un tram revisat i revela únicament els missatges que autoritzes. Tot passa en este dispositiu.",
  source: {
    title: "Preparar un lliurament",
    detail: "Importa, revisa i decidix què compartixes.",
  },
  viewer: {
    title: "Comprovar un lliurament",
    detail: "Conserva el rebut i demana context.",
  },
  demo: "Prova-ho amb una conversa fictícia",
  promise: "Sense comptes, sincronització ni enviament automàtic.",
};

export const unlock: Catalog["unlock"] = {
  eyebrow: "Magatzem independent d'este mode",
  title: {
    existing: "Desbloqueja el magatzem",
    fresh: "Crea un magatzem xifrat",
  },
  advice:
    "Utilitza una frase llarga i única: almenys {minChars} caràcters i com a màxim {maxBytes} bytes. No hi ha recuperació remota. Les còpies enviades són llegibles per a qui les rep.",
  phrase: "Frase del magatzem",
  confirmation: "Repetix la frase",
  submit: { existing: "Desbloqueja", fresh: "Crea el magatzem" },
};

export const cases: Catalog["cases"] = {
  title: "Els teus expedients",
  import: "Importa una conversa",
  open: {
    source: "Obri una petició",
    viewer: "Obri un lliurament o una ampliació",
  },
  scan: "Llig amb la càmera",
  duress: "Frase de coacció",
  empty: "No hi ha expedients en esta pàgina.",
  previous: "Pàgina anterior",
  next: "Pàgina següent",
};

export const demo: Catalog["demo"] = {
  conversation: {
    label: "Exemple fictici",
    otherLabel: "Un altre destinatari fictici",
    first: "La cita és dimarts.",
    second: "Denunciaré l'abocament.",
    third: "Si fas això, demà no tornes.",
  },
  eyebrow: "Exemple fictici · només en memòria",
  title: {
    decision: "La font decidix sobre el context",
    reading: "Comprova i demana context",
  },
  stages: {
    delivered: "Només s'ha compartit el {delivered}. A què es referix «això»?",
    requested: {
      one: "El {delivered} ja està autoritzat. Es proposa afegir només el {requested}; el {withheld} continua privat.",
      other:
        "El {delivered} ja està autoritzat. Es proposa afegir només el {requested}; els {withheld} continuen privats.",
    },
    granted: {
      one: "El missatge {requested} coincidix amb el rebut inicial. La posició {withheld} continua privada.",
      other:
        "El missatge {requested} coincidix amb el rebut inicial. Les posicions {withheld} continuen privades.",
    },
  },
  reading: "Lectura de l'exemple",
  receipt: "Identificador del rebut: {id}",
  recipient: "Mira exactament quina informació coneix el destinatari",
  filesLabel: "Fitxers coneguts pel destinatari",
  filesNote:
    "Estos són els fitxers complets de l'exemple que coneix el destinatari, inclosa la seua petició local. Els buits són posicions del rebut i inclouen farciment: no revelen quants missatges té el tram ni on comença. No inclouen noms ni dates de capçalera. Els cossos visibles poden identificar persones.",
  file: "Fitxer fictici {number}",
  request: "Demana l'anterior: {position}",
  deny: "Denega sense resposta",
  approve: "Compartix només el {position}",
  tampered: "Comprova una còpia modificada",
  otherReceipt: "Intenta continuar amb un altre rebut",
  backToReading: "Torna a la lectura vàlida",
  restart: "Reinicia l'exemple",
  leave: "Ix de l'exemple",
};
