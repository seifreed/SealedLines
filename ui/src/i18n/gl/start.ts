// Pantallas de entrada en gallego: inicio, almacén, expedientes y ejemplo.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("gl");
const list = listFor("gl");

export const home: Messages["home"] = {
  eyebrow: "Privacidade, posición a posición",
  title: "Dá o contexto.{break}Conserva a túa intimidade.",
  intro:
    "Comparte un tramo revisado e revela unicamente as mensaxes que autorices. Todo acontece neste dispositivo.",
  source: {
    title: "Preparar unha entrega",
    detail: "Importa, revisa e decide que compartir.",
  },
  viewer: {
    title: "Comprobar unha entrega",
    detail: "Conserva o recibo e pide contexto.",
  },
  demo: "Probar cunha conversa ficticia",
  promise: "Sen contas, sincronización nin envío automático.",
};

export const unlock: Messages["unlock"] = {
  eyebrow: "Almacén independente deste modo",
  title: {
    existing: "Desbloquear o almacén",
    fresh: "Crear un almacén cifrado",
  },
  advice: (minChars, maxBytes) =>
    `Usa unha frase longa e única: polo menos ${minChars} caracteres e como máximo ${maxBytes} bytes. Non hai recuperación remota. As copias enviadas son lexibles para quen as recibe.`,
  phrase: "Frase do almacén",
  confirmation: "Repite a frase",
  submit: { existing: "Desbloquear", fresh: "Crear o almacén" },
};

export const cases: Messages["cases"] = {
  title: "Os teus expedientes",
  import: "Importar unha conversa",
  open: {
    source: "Abrir unha petición",
    viewer: "Abrir unha entrega ou ampliación",
  },
  scan: "Ler coa cámara",
  duress: "Frase de coacción",
  empty: "Non hai expedientes nesta páxina.",
  previous: "Páxina anterior",
  next: "Páxina seguinte",
};

export const demo: Messages["demo"] = {
  eyebrow: "Exemplo ficticio · só en memoria",
  title: {
    decision: "A fonte decide sobre o contexto",
    reading: "Comproba e pide contexto",
  },
  stages: {
    delivered: ({ delivered }) =>
      `Só se compartiu a ${delivered}. A que se refire «iso»?`,
    requested: ({ delivered, requested, withheld }) =>
      `A ${delivered} xa está autorizada. Proponse engadir só a ${requested}; ${plural(withheld.length, { one: `a ${list(withheld)} permanece privada`, other: `as ${list(withheld)} permanecen privadas` })}.`,
    granted: ({ requested, withheld }) =>
      `A mensaxe ${requested} coincide co recibo inicial. ${plural(withheld.length, { one: `A posición ${list(withheld)} segue privada`, other: `As posicións ${list(withheld)} seguen privadas` })}.`,
  },
  reading: "Lectura do exemplo",
  receipt: "Identificador do recibo: {id}",
  recipient: "Ver exactamente que información coñece o destinatario",
  filesLabel: "Ficheiros coñecidos polo destinatario",
  filesNote:
    "Estes son os ficheiros completos do exemplo que coñece o destinatario, incluída a súa petición local. Os ocos son posicións do recibo e inclúen recheo: non revelan cantas mensaxes ten o tramo nin onde comeza. Non inclúen nomes nin datas de cabeceira. Os corpos visibles poden identificar persoas.",
  file: (number) => `Ficheiro ficticio ${number}`,
  request: (position) => `Pedir a anterior: ${position}`,
  deny: "Denegar sen resposta",
  approve: (position) => `Compartir só a ${position}`,
  tampered: "Comprobar unha copia modificada",
  otherReceipt: "Tentar continuar con outro recibo",
  backToReading: "Volver á lectura válida",
  restart: "Reiniciar o exemplo",
  leave: "Saír do exemplo",
};
