// Expediente y revisión previa a una salida, en catalán.
import type { Catalog } from "../messages";

export const caseFile: Catalog["caseFile"] = {
  eyebrow: {
    source: "Només tu · expedient de font",
    viewer: "Lectura vinculada al rebut",
  },
  untitled: "Lliurament conservat",
  open: { source: "Obre una petició", viewer: "Obre una ampliació" },
  scan: "Llegeix amb la càmera",
  checked: {
    summary: "Què s'ha comprovat",
    scope:
      "La signatura vincula les posicions visibles al tram signat per aquesta clau local. No acredita l'origen, l'autoria, les dates reals, la veracitat ni l'autenticitat de WhatsApp.",
    identifier: "Identificador complet",
    channel:
      "Acara'l per un altre canal de confiança. No es consulta cap servei.",
    copy: "Copia l'identificador",
    copied: "S'ha copiat l'identificador.",
  },
  comparison: {
    label: "Estat de l'acarament",
    results: {
      pendiente:
        "El missatge coincideix amb el rebut. Falta acarar l'identificador amb la font.",
      cotejado: "L'identificador coincideix amb el que has introduït.",
      discrepancia:
        "Els identificadors no coincideixen. S'han posat en pausa les peticions i les ampliacions.",
    },
    authorship:
      "Això no acredita qui va escriure el missatge ni si el xat original estava complet.",
    channel:
      "Compara l'identificador complet per un altre canal de confiança. Que siguin iguals no identifica per si sol una persona.",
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
    message: "Missatge {position}",
    ask: "Demana aquest missatge",
    title: "Demana el missatge {position}",
    body: "Es crearà una petició sense text, àlies ni dades de contacte. Fes-la arribar pel teu compte a la font. «Confirma» desa un fitxer; també la pots mostrar com a codis a la càmera de la font.",
  },
  previous: {
    context: "Context de {position}",
    ask: "Demana l'anterior",
    title: "Demana l'anterior a {position}",
    body: "Es demanarà únicament la posició contigua anterior. «Confirma» desa un fitxer; també la pots mostrar com a codis a la càmera de la font.",
    start: "És l'inici del tram.",
    visible: "L'anterior ja és visible.",
  },
  authorized: {
    title: "Ja autoritzat o reservat per exportar",
    count: {
      one: "{authorized} de {count} posició. L'escriptura local no confirma la recepció.",
      other:
        "{authorized} de {count} posicions. L'escriptura local no confirma la recepció.",
    },
    label: "Acumulat autoritzat",
    shareAgain: "Comparteix amb una altra persona",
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
    row: "Missatge {position} · {state}",
    cancel: "Cancel·la la petició",
    cancelBody:
      "Una resposta no s'incorporarà fins que es reactivi aquesta mateixa petició.",
    reactivate: "Reactiva la petició",
    reactivateBody:
      "Es conserva l'identificador original. Podràs tornar a importar-ne la resposta.",
  },
  operations: {
    title: "Sortides d'aquest dispositiu",
    empty: "No hi ha fitxers propis per recuperar.",
    initial: {
      written: "Lliurament inicial · Escrit localment",
      pending: "Lliurament inicial · Pendent de reintent",
    },
    other: {
      written: "Operació {operation} · Escrita localment",
      pending: "Operació {operation} · Pendent de reintent",
    },
    retry: "Revisa i repeteix l'exportació",
  },
  remove: "Elimina l'expedient local",
  removeBody:
    "No es poden retirar les còpies ja compartides. Si elimines l'expedient de font, no el podràs ampliar.",
};

export const preview: Catalog["preview"] = {
  eyebrow: {
    delivery: "Resum verificat · sense contingut fins que es desi",
    outgoing: "Revisió abans de compartir",
  },
  title: {
    grant: {
      one: "Comparteix només el {positions}",
      other: "Comparteix només els {positions}",
    },
    delivery: "Conserva aquest lliurament",
    outgoing: "El que podrà llegir",
  },
  summary: {
    labelled: {
      one: "Destinatari previst segons la teva etiqueta: {label}. Posició: {positions}.",
      other:
        "Destinatari previst segons la teva etiqueta: {label}. Posicions: {positions}.",
    },
    plain: { one: "Posició: {positions}.", other: "Posicions: {positions}." },
  },
  unproven:
    "Aquesta petició no prova la identitat. Comprova qui te l'ha enviada.",
  denied:
    "Ja havies denegat aquesta posició. La decisió anterior no l'autoritza.",
  output: "Només aquesta sortida",
  cumulative: "Acumulat després d'autoritzar",
  bodies:
    "Els noms i els telèfons escrits dins del cos es mantenen. Qui tingui el fitxer el podrà llegir i reenviar. Envia'l per un canal privat i comprova la destinació.",
  confirmAll: "Confirmo que tot el tram quedarà visible.",
  cancel: "Cancel·la i torna",
  deny: "Denega sense resposta",
  accept: {
    delivery: "Desa i mostra els missatges",
    outgoing: "Confirma i tria on desar",
  },
  codes: "Mostra com a codis",
};
