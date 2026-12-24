// Diálogos de protección en aranés: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Esfaçament de panic",
  scope:
    "Que vas a destrusir es magasèms chifrats d'aguest dispositiu: expedients, claus de signatura, peticions e gessudes pendentes. Non cau cap era frasa d'accès.",
  warning:
    "Non se pòt cap des.hèr e non i a cap de còpia. Que perderàs era possibilitat d'ampliar es liuraments que ja as hèt. Es fichèrs que ja an d'autes persones non s'esfacen cap.",
  aftermath:
    "En acabar, era aplicacion que torne ara pantalha iniciau sense cap de messatge, coma acabada d'installar. Qu'ei un esfaçament rasonable, non cap forense: que pòden demorar còpies de seguretat, instantanèes deth sistèma o rèstes en disc.",
  understood: "Que compreni que s'esfaçarà entà tostemp.",
  cancel: "Tornar sense esfaçar",
  current: {
    source: "Esfaçar sonque «Preparar un liurament»",
    viewer: "Esfaçar sonque «Comprovar un liurament»",
  },
  all: "Esfaçar es dus magasèms",
};

export const duress: Catalog["duress"] = {
  title: "Frasa de coaccion",
  purpose:
    "Qu'ei ua dusau frasa entà quan quauquarrés t'obligue a daurir era aplicacion. Se l'escriues en desblocar aguest mòde en lòc dera tua, que se destrusissen es magasèms des dus mòdes e que se'n daurís un de uet, coma en ua installacion naua.",
  warning:
    "Non i a cap d'avís ne de marcha endarrèr: qui l'escrigue, tanben tu per error, qu'ac esface tot. Non protegís cap dauant de qui ja a copiat eth magasèm o coneish era tua frasa reau.",
  secrecy:
    "Era aplicacion non indique cap se ja n'i a ua de sauvada, entà que tanpòc ac sàpie qui guarde era tua pantalha. Sauvar-ne ua auta que substituís era anteriora. Que vau sonque entad aguest mòde.",
  current: "Era tua frasa d'accès actuau d'aguest magasèm",
  phrase: "Frasa de coaccion (diferenta dera tua)",
  confirmation: "Repetís era frasa de coaccion",
  cancel: "Tornar",
  clear: "Trèir era frasa de coaccion",
  clearBody:
    "S'aguest mòde a ua frasa de coaccion, que deisharà de foncionar: escriuer-la en desblocar ja non esfaçarà arren. Era aplicacion non indique cap se n'i auie ua.",
  save: "Sauvar era frasa de coaccion",
};
