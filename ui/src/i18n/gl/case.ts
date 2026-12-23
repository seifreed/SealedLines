// Expediente y revisión previa a una salida, en gallego.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("gl");
const list = listFor("gl");

export const caseFile: Messages["caseFile"] = {
  eyebrow: {
    source: "Só ti · expediente de fonte",
    viewer: "Lectura vinculada ao recibo",
  },
  untitled: "Entrega conservada",
  open: { source: "Abrir unha petición", viewer: "Abrir unha ampliación" },
  scan: "Ler coa cámara",
  checked: {
    summary: "Que se comprobou",
    scope:
      "A sinatura vincula as posicións visibles ao tramo asinado por esta clave local. Non acredita orixe, autoría, datas reais, veracidade nin autenticidade de WhatsApp.",
    identifier: "Identificador completo",
    channel:
      "Cotéxao por outra canle de confianza. Non se consulta ningún servizo.",
    copy: "Copiar o identificador",
  },
  comparison: {
    label: "Estado do cotexo",
    results: {
      pendiente:
        "A mensaxe coincide co recibo. Falta cotexar o identificador coa fonte.",
      cotejado: "O identificador coincide co que introduciches.",
      discrepancia:
        "Os identificadores non coinciden. Pausáronse as peticións e as ampliacións.",
    },
    authorship:
      "Isto non acredita quen escribiu a mensaxe nin se a conversa orixinal estaba completa.",
    channel:
      "Compara o identificador completo por outra canle de confianza. A súa igualdade non identifica por si soa unha persoa.",
    state: "Estado do cotexo: {state}",
    states: {
      pendiente: "pendente",
      cotejado: "cotexado",
      discrepancia: "discrepancia",
    },
    received: "Identificador recibido por outra canle",
    submit: "Cotexar",
  },
  reading: {
    source: "Só ti: tramo completo",
    viewer: "Posicións do tramo",
  },
  request: {
    message: (position) => `Mensaxe ${position}`,
    ask: "Pedir esta mensaxe",
    title: (position) => `Pedir a mensaxe ${position}`,
    body: "Crearase unha petición sen texto, alias nin datos de contacto. Trasládalla pola túa conta á fonte. «Confirmar» garda un ficheiro; tamén a podes amosar como códigos á cámara da fonte.",
  },
  previous: {
    context: (position) => `Contexto de ${position}`,
    ask: "Pedir a anterior",
    title: (position) => `Pedir a anterior a ${position}`,
    body: "Solicitarase unicamente a posición contigua anterior. «Confirmar» garda un ficheiro; tamén a podes amosar como códigos á cámara da fonte.",
    start: "É o inicio do tramo.",
    visible: "A anterior xa é visible.",
  },
  authorized: {
    title: "Xa autorizado ou reservado para exportar",
    count: (authorized, total) =>
      `${authorized} de ${plural(total, {
        one: `${total} posición`,
        other: `${total} posicións`,
      })}. A escritura local non confirma a recepción.`,
    label: "Acumulado autorizado",
    shareAgain: "Compartir con outra persoa",
    shareAgainNote: "Creará outro expediente, clave e recibo.",
  },
  requests: {
    title: "Peticións locais",
    states: {
      satisfecha: "satisfeita",
      pendiente: "pendente",
      cancelada: "cancelada",
    },
    row: (position, state) => `Mensaxe ${position} · ${state}`,
    cancel: "Cancelar a petición",
    cancelBody:
      "Unha resposta non se incorporará ata reactivares esta mesma petición.",
    reactivate: "Reactivar a petición",
    reactivateBody:
      "Consérvase o identificador orixinal. Poderás volver importar a súa resposta.",
  },
  operations: {
    title: "Saídas deste dispositivo",
    empty: "Non hai ficheiros propios que recuperar.",
    initial: {
      written: "Entrega inicial · Escrita localmente",
      pending: "Entrega inicial · Pendente de reintento",
    },
    other: {
      written: (operation) => `Operación ${operation} · Escrita localmente`,
      pending: (operation) => `Operación ${operation} · Pendente de reintento`,
    },
    retry: "Revisar e repetir a exportación",
  },
  remove: "Eliminar o expediente local",
  removeBody:
    "Non se poden retirar copias xa compartidas. Se eliminas o expediente de fonte, non o poderás ampliar.",
};

export const preview: Messages["preview"] = {
  eyebrow: {
    delivery: "Resumo verificado · sen contido ata gardar",
    outgoing: "Revisión antes de compartir",
  },
  positions: (positions) => list(positions),
  title: {
    grant: (positions, count) =>
      `Compartir só ${plural(count, { one: "a", other: "as" })} ${positions}`,
    delivery: "Conservar esta entrega",
    outgoing: "O que poderá ler",
  },
  summary: {
    labelled: (count) =>
      `Destinatario previsto segundo a túa etiqueta: {label}. ${plural(count, {
        one: "Posición",
        other: "Posicións",
      })}: {positions}.`,
    plain: (positions, count) =>
      `${plural(count, { one: "Posición", other: "Posicións" })}: ${positions}.`,
  },
  unproven: "Esta petición non proba a identidade. Comproba quen cha enviou.",
  denied: "Xa denegaras esta posición. A decisión anterior non a autoriza.",
  output: "Só esta saída",
  cumulative: "Acumulado tras autorizar",
  bodies:
    "Os nomes e teléfonos escritos dentro do corpo mantéñense. Quen teña o ficheiro poderá lelo e reenvialo. Envíao por unha canle privada e comproba o destino.",
  confirmAll: "Confirmo que todo o tramo quedará visible.",
  cancel: "Cancelar e volver",
  deny: "Denegar sen resposta",
  accept: {
    delivery: "Gardar e amosar as mensaxes",
    outgoing: "Confirmar e elixir onde gardar",
  },
  codes: "Amosar como códigos",
};
