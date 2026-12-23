// Expediente y revisión previa a una salida, en valenciano.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("ca-valencia");
const list = listFor("ca-valencia");

export const caseFile: Messages["caseFile"] = {
  eyebrow: {
    source: "Només tu · expedient de font",
    viewer: "Lectura vinculada al rebut",
  },
  untitled: "Lliurament conservat",
  open: { source: "Obri una petició", viewer: "Obri una ampliació" },
  scan: "Llig amb la càmera",
  checked: {
    summary: "Què s'ha comprovat",
    scope:
      "La signatura vincula les posicions visibles al tram signat per esta clau local. No acredita l'origen, l'autoria, les dates reals, la veracitat ni l'autenticitat de WhatsApp.",
    identifier: "Identificador complet",
    channel:
      "Acara'l per un altre canal de confiança. No es consulta cap servici.",
    copy: "Copia l'identificador",
  },
  comparison: {
    label: "Estat de l'acarament",
    results: {
      pendiente:
        "El missatge coincidix amb el rebut. Falta acarar l'identificador amb la font.",
      cotejado: "L'identificador coincidix amb el que has introduït.",
      discrepancia:
        "Els identificadors no coincidixen. S'han posat en pausa les peticions i les ampliacions.",
    },
    authorship:
      "Açò no acredita qui va escriure el missatge ni si el xat original estava complet.",
    channel:
      "Compara l'identificador complet per un altre canal de confiança. Que siguen iguals no identifica per si sol una persona.",
    state: "Estat de l'acarament: {state}",
    states: {
      pendiente: "pendent",
      cotejado: "acarat",
      discrepancia: "discrepància",
    },
    received: "Identificador rebut per un altre canal",
    submit: "Acara",
  },
  reading: {
    source: "Només tu: tram complet",
    viewer: "Posicions del tram",
  },
  request: {
    message: (position) => `Missatge ${position}`,
    ask: "Demana este missatge",
    title: (position) => `Demana el missatge ${position}`,
    body: "Es crearà una petició sense text, àlies ni dades de contacte. Fes-la arribar pel teu compte a la font. «Confirma» guarda un fitxer; també la pots mostrar com a codis a la càmera de la font.",
  },
  previous: {
    context: (position) => `Context de ${position}`,
    ask: "Demana l'anterior",
    title: (position) => `Demana l'anterior a ${position}`,
    body: "Es demanarà únicament la posició contigua anterior. «Confirma» guarda un fitxer; també la pots mostrar com a codis a la càmera de la font.",
    start: "És l'inici del tram.",
    visible: "L'anterior ja és visible.",
  },
  authorized: {
    title: "Ja autoritzat o reservat per a exportar",
    count: (authorized, total) =>
      `${authorized} de ${plural(total, {
        one: `${total} posició`,
        other: `${total} posicions`,
      })}. L'escriptura local no confirma la recepció.`,
    label: "Acumulat autoritzat",
    shareAgain: "Compartix amb una altra persona",
    shareAgainNote:
      "Crearà un altre expedient, una altra clau i un altre rebut.",
  },
  requests: {
    title: "Peticions locals",
    states: {
      satisfecha: "satisfeta",
      pendiente: "pendent",
      cancelada: "cancel·lada",
    },
    row: (position, state) => `Missatge ${position} · ${state}`,
    cancel: "Cancel·la la petició",
    cancelBody:
      "Una resposta no s'incorporarà fins que es reactive esta mateixa petició.",
    reactivate: "Reactiva la petició",
    reactivateBody:
      "Es conserva l'identificador original. Podràs tornar a importar-ne la resposta.",
  },
  operations: {
    title: "Eixides d'este dispositiu",
    empty: "No hi ha fitxers propis per a recuperar.",
    initial: {
      written: "Lliurament inicial · Escrit localment",
      pending: "Lliurament inicial · Pendent de reintent",
    },
    other: {
      written: (operation) => `Operació ${operation} · Escrita localment`,
      pending: (operation) => `Operació ${operation} · Pendent de reintent`,
    },
    retry: "Revisa i repetix l'exportació",
  },
  remove: "Elimina l'expedient local",
  removeBody:
    "No es poden retirar les còpies ja compartides. Si elimines l'expedient de font, no el podràs ampliar.",
};

export const preview: Messages["preview"] = {
  eyebrow: {
    delivery: "Resum verificat · sense contingut fins que es guarde",
    outgoing: "Revisió abans de compartir",
  },
  positions: (positions) => list(positions),
  title: {
    grant: (positions, count) =>
      `Compartix només ${plural(count, { one: "el", other: "els" })} ${positions}`,
    delivery: "Conserva este lliurament",
    outgoing: "El que podrà llegir",
  },
  summary: {
    labelled: (count) =>
      `Destinatari previst segons la teua etiqueta: {label}. ${plural(count, {
        one: "Posició",
        other: "Posicions",
      })}: {positions}.`,
    plain: (positions, count) =>
      `${plural(count, { one: "Posició", other: "Posicions" })}: ${positions}.`,
  },
  unproven: "Esta petició no prova la identitat. Comprova qui te l'ha enviada.",
  denied: "Ja havies denegat esta posició. La decisió anterior no l'autoritza.",
  output: "Només esta eixida",
  cumulative: "Acumulat després d'autoritzar",
  bodies:
    "Els noms i els telèfons escrits dins del cos es mantenen. Qui tinga el fitxer el podrà llegir i reenviar. Envia'l per un canal privat i comprova la destinació.",
  confirmAll: "Confirme que tot el tram quedarà visible.",
  cancel: "Cancel·la i torna",
  deny: "Denega sense resposta",
  accept: {
    delivery: "Guarda i mostra els missatges",
    outgoing: "Confirma i tria on guardar",
  },
  codes: "Mostra com a codis",
};
