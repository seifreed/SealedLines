// Carcasa en gallego: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Catalog } from "../messages";

export const app: Catalog["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · ir ao inicio",
  taglines: {
    source: "Preparar unha entrega",
    viewer: "Comprobar unha entrega",
  },
  motto: "Comparte unha mensaxe. Conserva o resto en privado.",
  zoomIn: "Ampliar ao {percent} %",
  zoomOut: "Volver ao {percent} %",
  locked: "Bloqueado",
  unlocked: "Almacén aberto",
  lock: "Bloquear",
  leaveMode: "Saír do modo",
  panic: "Borrado de pánico",
  language: "Lingua",
};

export const footer: Catalog["footer"] = {
  summary: "Alcance e privacidade",
  scope:
    "SealedLines comproba a coherencia cun tramo asinado localmente. Non é un certificado de autenticidade de WhatsApp nin unha proba de veracidade ou de validez xudicial. A primeira clave débese cotexar por outra canle de confianza. Os ocos revelan posicións e o tamaño do tramo; os corpos poden identificar persoas.",
  limits:
    "O cifrado protexe o almacén pechado. Non evita capturas, copias de memoria, reenvíos nin copias de seguridade do sistema. Unha entrega previa non se pode revogar. Os ficheiros intercámbianse manualmente por unha canle elixida polas persoas, ou como códigos dunha pantalla á cámara doutro equipo, sen rede.",
  status: "SealedLines · Sen conexión en execución",
};

export const covered: Catalog["covered"] = {
  title: "Vista cuberta",
  body: "Volve a esta xanela para continuar. O almacén bloquéase por inactividade e por eventos do sistema.",
  uncover: "Volver a esta vista",
};

export const crash: Catalog["crash"] = {
  body: "A pantalla deixou de funcionar. Os teus datos seguen protexidos no almacén. Recarga para continuar.",
  reload: "Recargar",
};

export const errors: Catalog["errors"] = {
  rejected: "Non se puido completar a operación. Volve abrir o almacén.",
  locked: "Almacén bloqueado. Volve elixir o modo.",
  zoom: "Non se puido cambiar o tamaño. Téntao de novo.",
  copy: "Selecciona o identificador e cópiao co teclado.",
};

export const confirm: Catalog["confirm"] = {
  back: "Volver",
  codes: "Amosar como códigos",
  accept: "Confirmar",
};

export const pager: Catalog["pager"] = {
  page: "Páxina {number}",
};

export const lines: Catalog["lines"] = {
  label: "Mensaxes",
  position: "Posición {position}",
  private: "Mensaxe privada",
  alias: "Alias {alias}",
  added: "Nova",
  authorized: "Xa autorizada",
  sourceOnly: "Só ti",
};

export const exposure: Catalog["exposure"] = {
  label: "Informe de exposición",
  title: "Información que quedará compartida",
  total: "Mensaxes do tramo",
  shared: "Mensaxes compartidas ou reservadas",
  private: "Mensaxes privadas",
  kept: "Mensaxes conservadas en privado",
  percent: "{value} %",
  header:
    "Da cabeceira do ficheiro orixinal non se comparte nada: nin datas nin nomes. Cada mensaxe viaxa só co seu alias e o seu texto.",
  note: "É un reconto de mensaxes, non unha medida de anonimato. Inclúe o autorizado antes e esta proposta; non confirma a recepción. Os nomes, as datas e outros datos escritos dentro do corpo mantéñense.",
};

export const dialogs: Catalog["dialogs"] = {
  transcript: "Conversa exportada",
  exchange: "Ficheiro SealedLines",
};

export const files: Catalog["files"] = {
  initial: "entrega",
  request: "peticion",
  grant: "ampliacion",
};
