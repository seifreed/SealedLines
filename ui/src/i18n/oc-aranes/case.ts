// Expediente y revisión previa a una salida, en aranés.
import type { Catalog } from "../messages";

export const caseFile: Catalog["caseFile"] = {
  eyebrow: {
    source: "Sonque tu · expedient de hònt",
    viewer: "Lectura ligada ath recebut",
  },
  untitled: "Liurament sauvat",
  open: { source: "Daurir ua peticion", viewer: "Daurir ua ampliacion" },
  scan: "Liéger damb era camèra",
  checked: {
    summary: "Qué s'a comprovat",
    scope:
      "Era signatura que ligue es posicions visibles ath tram signat per aguesta clau locau. Non acredite cap origina, autoria, dates reaus, veracitat ne autenticitat de WhatsApp.",
    identifier: "Identificador complet",
    channel:
      "Compara-lo per un aute canau de confiança. Non se consulte cap de servici.",
    copy: "Copiar er identificador",
    copied: "S'a copiat er identificador.",
  },
  comparison: {
    label: "Estat dera comparason",
    results: {
      pendiente:
        "Eth messatge que coincidís damb eth recebut. Que manque comparar er identificador damb era hònt.",
      cotejado: "Er identificador que coincidís damb eth qu'as introdusit.",
      discrepancia:
        "Es identificadors non coincidissen cap. Que s'an pausat es peticions e es ampliacions.",
    },
    authorship:
      "Açò non acredite cap qui escriuec eth messatge ne s'eth chat originau ère complet.",
    channel:
      "Compara er identificador complet per un aute canau de confiança. Era sua egalitat non identifique cap per era soleta ua persona.",
    state: "Estat dera comparason: {state}",
    states: {
      pendiente: "pendent",
      cotejado: "comparat",
      discrepancia: "discrepància",
    },
    received: "Identificador recebut per un aute canau",
    submit: "Comparar",
  },
  reading: {
    source: "Sonque tu: tram complet",
    viewer: "Posicions deth tram",
  },
  request: {
    message: "Messatge {position}",
    ask: "Demanar aguest messatge",
    title: "Demanar eth messatge {position}",
    body: "Que se crearà ua peticion sense tèxte, alias ne donades de contacte. Hè-la arribar tu madeish ara hònt. «Confirmar» que sauve un fichèr; tanben la pòs mostrar coma còdis ara camèra dera hònt.",
  },
  previous: {
    context: "Contèxte de {position}",
    ask: "Demanar er anterior",
    title: "Demanar er anterior a {position}",
    body: "Que se demanarà sonque era posicion contigua anteriora. «Confirmar» que sauve un fichèr; tanben la pòs mostrar coma còdis ara camèra dera hònt.",
    start: "Qu'ei er inici deth tram.",
    visible: "Er anterior ja ei visible.",
  },
  authorized: {
    title: "Ja autorizat o reservat entà exportar",
    count: {
      one: "{authorized} de {count} posicion. Era escritura locau non confirme cap era recepcion.",
      other:
        "{authorized} de {count} posicions. Era escritura locau non confirme cap era recepcion.",
    },
    label: "Acumulat autorizat",
    shareAgain: "Compartir damb ua auta persona",
    shareAgainNote: "Que crearà un aute expedient, clau e recebut.",
  },
  requests: {
    title: "Peticions locaus",
    states: {
      satisfecha: "satisfèta",
      pendiente: "pendenta",
      cancelada: "anullada",
    },
    row: "Messatge {position} · {state}",
    cancel: "Anullar era peticion",
    cancelBody:
      "Ua responsa non s'incorporarà cap enquia reactivar aguesta madeisha peticion.",
    reactivate: "Reactivar era peticion",
    reactivateBody:
      "Que se sauve er identificador originau. Que poiràs tornar a importar era sua responsa.",
  },
  operations: {
    title: "Gessudes d'aguest dispositiu",
    empty: "Non i a cap de fichèr pròpri entà recuperar.",
    initial: {
      written: "Liurament iniciau · Escrit locaument",
      pending: "Liurament iniciau · Pendent de tornar a sajar",
    },
    other: {
      written: "Operacion {operation} · Escrita locaument",
      pending: "Operacion {operation} · Pendenta de tornar a sajar",
    },
    retry: "Revisar e repetir era exportacion",
  },
  remove: "Eliminar er expedient locau",
  removeBody:
    "Non se pòden cap retirar es còpies ja compartides. S'elimines er expedient de hònt, non lo poiràs cap ampliar.",
};

export const preview: Catalog["preview"] = {
  eyebrow: {
    delivery: "Resumit verificat · sense contengut enquia sauvar",
    outgoing: "Revision abans de compartir",
  },
  title: {
    grant: {
      one: "Compartir sonque eth {positions}",
      other: "Compartir sonque es {positions}",
    },
    delivery: "Sauvar aguest liurament",
    outgoing: "Çò que poirà liéger",
  },
  summary: {
    labelled: {
      one: "Destinatari previst segontes era tua etiqueta: {label}. Posicion: {positions}.",
      other:
        "Destinatari previst segontes era tua etiqueta: {label}. Posicions: {positions}.",
    },
    plain: { one: "Posicion: {positions}.", other: "Posicions: {positions}." },
  },
  unproven:
    "Aguesta peticion non pròve cap era identitat. Compròva qui te l'a enviada.",
  denied:
    "Ja auies denegat aguesta posicion. Era decision anteriora non l'autorize cap.",
  output: "Sonque aguesta gessuda",
  cumulative: "Acumulat dempús d'autorizar",
  bodies:
    "Es nòms e telefons escrits laguens deth còs que se mantien. Qui age eth fichèr que lo poirà liéger e reenviar. Envia-lo per un canau privat e compròva eth destin.",
  confirmAll: "Que confirmi que tot eth tram demorarà visible.",
  cancel: "Anullar e tornar",
  deny: "Denegar sense responsa",
  accept: {
    delivery: "Sauvar e mostrar es messatges",
    outgoing: "Confirmar e trigar a on sauvar",
  },
  codes: "Mostrar coma còdis",
};
