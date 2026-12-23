// Intercambio sin archivos en aranés: códigos en pantalla y lectura con cámara.
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("oc-aranes");

export const codes: Messages["codes"] = {
  empty: "Non i a cap de còdi entà mostrar.",
  kinds: {
    initial: "Prumèr liurament",
    request: "Peticion",
    grant: "Ampliacion",
  },
  eyebrow: (kind) => `Escambi sense fichèrs · ${kind}`,
  title: "Mòstra aguesti còdis ara auta camèra",
  instructions: (total, bytes) =>
    `En aute aparelh, tria «Liéger damb era camèra» e apunta entad aguesta pantalha. ${plural(
      total,
      {
        one: "Qu'ei un solet còdi.",
        other: `Que son ${total} còdis que se repetissen en bocla enquia qu'er aute aparelh les age toti.`,
      },
    )} Que contien es madeishi ${bytes} bytes qu'eth fichèr d'escambi.`,
  position: (current, total) => `Còdi ${current} de ${total}`,
  manual: "Auançament manuau, sense animacion",
  previous: "Còdi anterior",
  next: "Còdi següent",
  warning:
    "Qui veigue o enregistre aguesta pantalha qu'obtie çò de madeish que damb eth fichèr: çò qu'as autorizat e arren mès. Compròva qui as dauant. Mostrar-les non confirme cap que s'agen liejut.",
  done: "Retirar es còdis",
};

export const scan: Messages["scan"] = {
  eyebrow: "Escambi sense fichèrs",
  title: "Liéger damb era camèra",
  failures: {
    denied:
      "Non i a cap de permís entà tier era camèra. Que lo pòs autrejar enes paramètres deth sistèma o seguir damb er escambi per fichèr.",
    missing:
      "Non s'a trobat cap de camèra en aguest aparelh. Seguís damb er escambi per fichèr.",
    busy: "Era camèra qu'ei ocupada o non respon. Barra d'autes aplicacions que la tien o seguís damb er escambi per fichèr.",
    unavailable:
      "Era camèra non ei cap disponibla en aguest aparelh. Seguís damb er escambi per fichèr.",
  },
  instructions:
    "Apunta era camèra entàs còdis der aute aparelh enquia completar era lectura. Es imatges que s'analisen en aguest dispositiu e non se sauven cap. Era camèra que se barre en acabar, en anullar e en blocar.",
  camera: "Vista dera camèra",
  opening: "Se daurís era camèra…",
  searching: "Se cèrque eth prumèr còdi…",
  progress: (received, total) => `Trames recebudes: ${received} de ${total}`,
  progressLabel: "Trames recebudes",
  cancel: "Anullar era lectura",
  back: "Tornar",
  file: {
    source: "Daurir un fichèr de peticion",
    viewer: "Daurir un fichèr de liurament o d'ampliacion",
  },
};
