// Diálogos de protección en valenciano: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Esborrament de pànic",
  scope:
    "Estàs a punt de destruir els magatzems xifrats d'este dispositiu: expedients, claus de signatura, peticions i eixides pendents. No cal la frase.",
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
  all: "Esborra els dos magatzems",
};

export const duress: Catalog["duress"] = {
  title: "Frase de coacció",
  purpose:
    "És una segona frase per a quan algú t'obligue a obrir l'aplicació. Si l'escrius en desbloquejar este mode en lloc de la teua, es destruïxen els magatzems dels dos modes i se n'obri un de buit, com en una instal·lació nova.",
  warning:
    "No hi ha cap avís ni marxa arrere: qui l'escriga, tu també per error, ho esborra tot. No protegix davant de qui ja ha copiat el magatzem o coneix la teua frase real.",
  secrecy:
    "L'aplicació no indica si ja n'hi ha una de guardada, perquè tampoc ho sàpiga qui mire la teua pantalla. Guardar-ne una altra substituïx l'anterior. Val només per a este mode.",
  current: "La teua frase actual d'este magatzem",
  phrase: "Frase de coacció (diferent de la teua)",
  confirmation: "Repetix la frase de coacció",
  cancel: "Torna",
  clear: "Lleva la frase de coacció",
  clearBody:
    "Si este mode té una frase de coacció, deixarà de funcionar: escriure-la en desbloquejar ja no esborrarà res. L'aplicació no indica si n'hi havia cap.",
  save: "Guarda la frase de coacció",
};
