// Pantallas de entrada en catalán: inicio, almacén, expedientes y ejemplo.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("ca");
const list = listFor("ca");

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
    delivered: ({ delivered }) =>
      `Només s'ha compartit el ${delivered}. A què es refereix «això»?`,
    requested: ({ delivered, requested, withheld }) =>
      `El ${delivered} ja està autoritzat. Es proposa afegir només el ${requested}; ${plural(withheld.length, { one: `el ${list(withheld)} continua privat`, other: `els ${list(withheld)} continuen privats` })}.`,
    granted: ({ requested, withheld }) =>
      `El missatge ${requested} coincideix amb el rebut inicial. ${plural(withheld.length, { one: `La posició ${list(withheld)} continua privada`, other: `Les posicions ${list(withheld)} continuen privades` })}.`,
  },
  reading: "Lectura de l'exemple",
  receipt: "Identificador del rebut: {id}",
  recipient: "Mira exactament quina informació coneix el destinatari",
  filesLabel: "Fitxers coneguts pel destinatari",
  filesNote:
    "Aquests són els fitxers complets de l'exemple que coneix el destinatari, inclosa la seva petició local. Els buits són posicions del rebut i inclouen farciment: no revelen quants missatges té el tram ni on comença. No inclouen noms ni dates de capçalera. Els cossos visibles poden identificar persones.",
  file: (number) => `Fitxer fictici ${number}`,
  request: (position) => `Demana l'anterior: ${position}`,
  deny: "Denega sense resposta",
  approve: (position) => `Comparteix només el ${position}`,
  tampered: "Comprova una còpia modificada",
  otherReceipt: "Intenta continuar amb un altre rebut",
  backToReading: "Torna a la lectura vàlida",
  restart: "Reinicia l'exemple",
  leave: "Surt de l'exemple",
};
