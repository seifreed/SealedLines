// Diálogos de protección en catalán: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Esborrament de pànic",
  scope:
    "Estàs a punt de destruir els magatzems xifrats d'aquest dispositiu: expedients, claus de signatura, peticions i sortides pendents. No cal la frase.",
  warning:
    "No es pot desfer i no hi ha cap còpia. Perdràs la possibilitat d'ampliar els lliuraments que ja has fet. Els fitxers que ja tenen altres persones no s'esborren.",
  aftermath:
    "En acabar, l'aplicació torna a la pantalla inicial sense cap missatge, com acabada d'instal·lar. És un esborrament raonable, no forense: hi poden quedar còpies de seguretat, instantànies del sistema o restes al disc.",
  understood: "Entenc que s'esborrarà per sempre.",
  cancel: "Torna sense esborrar",
  current: {
    source: "Esborra només «Preparar un lliurament»",
    viewer: "Esborra només «Comprovar un lliurament»",
  },
  all: "Esborra tots dos magatzems",
};

export const duress: Catalog["duress"] = {
  title: "Frase de coacció",
  purpose:
    "És una segona frase per a quan algú t'obligui a obrir l'aplicació. Si l'escrius en desbloquejar aquest mode en lloc de la teva, es destrueixen els magatzems de tots dos modes i se n'obre un de buit, com en una instal·lació nova.",
  warning:
    "No hi ha cap avís ni marxa enrere: qui l'escrigui, tu també per error, ho esborra tot. No protegeix davant de qui ja ha copiat el magatzem o coneix la teva frase real.",
  secrecy:
    "L'aplicació no indica si ja n'hi ha una de desada, perquè tampoc ho sàpiga qui miri la teva pantalla. Desar-ne una altra substitueix l'anterior. Val només per a aquest mode.",
  current: "La teva frase actual d'aquest magatzem",
  phrase: "Frase de coacció (diferent de la teva)",
  confirmation: "Repeteix la frase de coacció",
  cancel: "Torna",
  clear: "Treu la frase de coacció",
  clearBody:
    "Si aquest mode té una frase de coacció, deixarà de funcionar: escriure-la en desbloquejar ja no esborrarà res. L'aplicació no indica si n'hi havia cap.",
  save: "Desa la frase de coacció",
};
