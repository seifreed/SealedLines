// Diálogos de protección en gallego: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Borrado de pánico",
  scope:
    "Vas destruír os almacéns cifrados deste dispositivo: expedientes, claves de sinatura, peticións e saídas pendentes. Non fai falta a frase.",
  warning:
    "Non se pode desfacer e non hai copia. Perderás a posibilidade de ampliar as entregas que xa fixeches. Os ficheiros que xa teñen outras persoas non se borran.",
  aftermath:
    "Ao rematar, a aplicación volve á pantalla inicial sen ningunha mensaxe, como acabada de instalar. É un borrado razoable, non forense: poden quedar copias de seguridade, instantáneas do sistema ou restos no disco.",
  understood: "Entendo que se borrará para sempre.",
  cancel: "Volver sen borrar",
  current: {
    source: "Borrar só «Preparar unha entrega»",
    viewer: "Borrar só «Comprobar unha entrega»",
  },
  all: "Borrar os dous almacéns",
};

export const duress: Catalog["duress"] = {
  title: "Frase de coacción",
  purpose:
    "É unha segunda frase para cando alguén te obrigue a abrir a aplicación. Se a escribes ao desbloquear este modo en lugar da túa, destrúense os almacéns dos dous modos e ábrese un baleiro, coma nunha instalación nova.",
  warning:
    "Non hai aviso nin volta atrás: quen a escriba, tamén ti por erro, bórrao todo. Non protexe fronte a quen xa copiou o almacén ou coñece a túa frase real.",
  secrecy:
    "A aplicación non indica se xa hai unha gardada, para que tampouco o saiba quen mire a túa pantalla. Gardar outra substitúe a anterior. Vale só para este modo.",
  current: "A túa frase actual deste almacén",
  phrase: "Frase de coacción (distinta da túa)",
  confirmation: "Repite a frase de coacción",
  cancel: "Volver",
  clear: "Quitar a frase de coacción",
  clearBody:
    "Se este modo ten unha frase de coacción, deixará de funcionar: escribila ao desbloquear xa non borrará nada. A aplicación non indica se había unha.",
  save: "Gardar a frase de coacción",
};
