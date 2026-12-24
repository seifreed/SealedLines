// Pantallas de entrada en gallego: inicio, almacén, expedientes y ejemplo.
import type { Catalog } from "../messages";

export const home: Catalog["home"] = {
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

export const unlock: Catalog["unlock"] = {
  eyebrow: "Almacén independente deste modo",
  title: {
    existing: "Desbloquear o almacén",
    fresh: "Crear un almacén cifrado",
  },
  advice:
    "Usa unha frase longa e única: polo menos {minChars} caracteres e como máximo {maxBytes} bytes. Non hai recuperación remota. As copias enviadas son lexibles para quen as recibe.",
  phrase: "Frase do almacén",
  confirmation: "Repite a frase",
  submit: { existing: "Desbloquear", fresh: "Crear o almacén" },
};

export const cases: Catalog["cases"] = {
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

export const demo: Catalog["demo"] = {
  conversation: {
    label: "Exemplo ficticio",
    otherLabel: "Outro destinatario ficticio",
    first: "A cita é o martes.",
    second: "Vou denunciar a vertedura.",
    third: "Se fas iso, non volvas mañá.",
  },
  eyebrow: "Exemplo ficticio · só en memoria",
  title: {
    decision: "A fonte decide sobre o contexto",
    reading: "Comproba e pide contexto",
  },
  stages: {
    delivered: "Só se compartiu a {delivered}. A que se refire «iso»?",
    requested: {
      one: "A {delivered} xa está autorizada. Proponse engadir só a {requested}; a {withheld} permanece privada.",
      other:
        "A {delivered} xa está autorizada. Proponse engadir só a {requested}; as {withheld} permanecen privadas.",
    },
    granted: {
      one: "A mensaxe {requested} coincide co recibo inicial. A posición {withheld} segue privada.",
      other:
        "A mensaxe {requested} coincide co recibo inicial. As posicións {withheld} seguen privadas.",
    },
  },
  reading: "Lectura do exemplo",
  receipt: "Identificador do recibo: {id}",
  recipient: "Ver exactamente que información coñece o destinatario",
  filesLabel: "Ficheiros coñecidos polo destinatario",
  filesNote:
    "Estes son os ficheiros completos do exemplo que coñece o destinatario, incluída a súa petición local. Os ocos son posicións do recibo e inclúen recheo: non revelan cantas mensaxes ten o tramo nin onde comeza. Non inclúen nomes nin datas de cabeceira. Os corpos visibles poden identificar persoas.",
  file: "Ficheiro ficticio {number}",
  request: "Pedir a anterior: {position}",
  deny: "Denegar sen resposta",
  approve: "Compartir só a {position}",
  tampered: "Comprobar unha copia modificada",
  otherReceipt: "Tentar continuar con outro recibo",
  backToReading: "Volver á lectura válida",
  restart: "Reiniciar o exemplo",
  leave: "Saír do exemplo",
};
