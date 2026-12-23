// Pantallas de entrada en gallego: inicio, almacén, expedientes y ejemplo.
import type { Messages } from "../messages";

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
    delivered: "Só se compartiu a 03. A que se refire «iso»?",
    requested:
      "A 03 xa está autorizada. Proponse engadir só a 02; a 01 permanece privada.",
    granted:
      "A mensaxe 02 coincide co recibo inicial. A posición 01 segue privada.",
  },
  reading: "Lectura do exemplo",
  receipt: "Identificador do recibo: {id}",
  recipient: "Ver exactamente que información coñece o destinatario",
  filesLabel: "Ficheiros coñecidos polo destinatario",
  filesNote:
    "Estes son os ficheiros completos do exemplo que coñece o destinatario, incluída a súa petición local. Os ocos revelan o tamaño e as posicións do tramo. Non inclúen nomes nin datas de cabeceira. Os corpos visibles poden identificar persoas.",
  file: (number) => `Ficheiro ficticio ${number}`,
  request: "Pedir a anterior: 02",
  deny: "Denegar sen resposta",
  approve: "Compartir só a 02",
  tampered: "Comprobar unha copia modificada",
  otherReceipt: "Tentar continuar con outro recibo",
  backToReading: "Volver á lectura válida",
  restart: "Reiniciar o exemplo",
  leave: "Saír do exemplo",
};
