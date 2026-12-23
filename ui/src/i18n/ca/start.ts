// Pantallas de entrada en catalán: inicio, almacén, expedientes y ejemplo.
import type { Messages } from "../messages";

export const home: Messages["home"] = {
  eyebrow: "Privadesa, posició a posició",
  title: "Dona el context.{break}Conserva la teva intimitat.",
  intro:
    "Comparteix un tram revisat i revela únicament els missatges que autoritzis. Tot passa en aquest dispositiu.",
  source: {
    title: "Preparar un lliurament",
    detail: "Importa, revisa i decideix què comparteixes.",
  },
  viewer: {
    title: "Comprovar un lliurament",
    detail: "Conserva el rebut i demana context.",
  },
  demo: "Prova-ho amb una conversa fictícia",
  promise: "Sense comptes, sincronització ni enviament automàtic.",
};

export const unlock: Messages["unlock"] = {
  eyebrow: "Magatzem independent d'aquest mode",
  title: {
    existing: "Desbloqueja el magatzem",
    fresh: "Crea un magatzem xifrat",
  },
  advice: (minChars, maxBytes) =>
    `Fes servir una frase llarga i única: almenys ${minChars} caràcters i com a màxim ${maxBytes} bytes. No hi ha recuperació remota. Les còpies enviades són llegibles per a qui les rep.`,
  phrase: "Frase del magatzem",
  confirmation: "Repeteix la frase",
  submit: { existing: "Desbloqueja", fresh: "Crea el magatzem" },
};

export const cases: Messages["cases"] = {
  title: "Els teus expedients",
  import: "Importa una conversa",
  open: {
    source: "Obre una petició",
    viewer: "Obre un lliurament o una ampliació",
  },
  scan: "Llegeix amb la càmera",
  duress: "Frase de coacció",
  empty: "No hi ha expedients en aquesta pàgina.",
  previous: "Pàgina anterior",
  next: "Pàgina següent",
};

export const demo: Messages["demo"] = {
  eyebrow: "Exemple fictici · només en memòria",
  title: {
    decision: "La font decideix sobre el context",
    reading: "Comprova i demana context",
  },
  stages: {
    delivered: "Només s'ha compartit el 03. A què es refereix «això»?",
    requested:
      "El 03 ja està autoritzat. Es proposa afegir només el 02; el 01 continua privat.",
    granted:
      "El missatge 02 coincideix amb el rebut inicial. La posició 01 continua privada.",
  },
  reading: "Lectura de l'exemple",
  receipt: "Identificador del rebut: {id}",
  recipient: "Mira exactament quina informació coneix el destinatari",
  filesLabel: "Fitxers coneguts pel destinatari",
  filesNote:
    "Aquests són els fitxers complets de l'exemple que coneix el destinatari, inclosa la seva petició local. Els buits revelen la mida i les posicions del tram. No inclouen noms ni dates de capçalera. Els cossos visibles poden identificar persones.",
  file: (number) => `Fitxer fictici ${number}`,
  request: "Demana l'anterior: 02",
  deny: "Denega sense resposta",
  approve: "Comparteix només el 02",
  tampered: "Comprova una còpia modificada",
  otherReceipt: "Intenta continuar amb un altre rebut",
  backToReading: "Torna a la lectura vàlida",
  restart: "Reinicia l'exemple",
  leave: "Surt de l'exemple",
};
