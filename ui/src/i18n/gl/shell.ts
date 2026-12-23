// Carcasa en gallego: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Messages } from "../messages";

export const app: Messages["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · ir ao inicio",
  taglines: {
    source: "Preparar unha entrega",
    viewer: "Comprobar unha entrega",
  },
  motto: "Comparte unha mensaxe. Conserva o resto en privado.",
  zoomIn: (percent) => `Ampliar ao ${percent} %`,
  zoomOut: (percent) => `Volver ao ${percent} %`,
  locked: "Bloqueado",
  unlocked: "Almacén aberto",
  lock: "Bloquear",
  leaveMode: "Saír do modo",
  panic: "Borrado de pánico",
  language: "Lingua",
};

export const footer: Messages["footer"] = {
  summary: "Alcance e privacidade",
  scope:
    "SealedLines comproba a coherencia cun tramo asinado localmente. Non é un certificado de autenticidade de WhatsApp nin unha proba de veracidade ou de validez xudicial. A primeira clave débese cotexar por outra canle de confianza. Os ocos revelan posicións e o tamaño do tramo; os corpos poden identificar persoas.",
  limits:
    "O cifrado protexe o almacén pechado. Non evita capturas, copias de memoria, reenvíos nin copias de seguridade do sistema. Unha entrega previa non se pode revogar. Os ficheiros intercámbianse manualmente por unha canle elixida polas persoas, ou como códigos dunha pantalla á cámara doutro equipo, sen rede.",
  status: "SealedLines · Sen conexión en execución",
};

export const covered: Messages["covered"] = {
  title: "Vista cuberta",
  body: "Volve a esta xanela para continuar. O almacén bloquéase por inactividade e por eventos do sistema.",
  uncover: "Volver a esta vista",
};

export const crash: Messages["crash"] = {
  body: "A pantalla deixou de funcionar. Os teus datos seguen protexidos no almacén. Recarga para continuar.",
  reload: "Recargar",
};

export const errors: Messages["errors"] = {
  rejected: "Non se puido completar a operación. Volve abrir o almacén.",
  locked: "Almacén bloqueado. Volve elixir o modo.",
  zoom: "Non se puido cambiar o tamaño. Téntao de novo.",
  copy: "Selecciona o identificador e cópiao co teclado.",
};

export const confirm: Messages["confirm"] = {
  back: "Volver",
  codes: "Amosar como códigos",
  accept: "Confirmar",
};

export const pager: Messages["pager"] = {
  page: (number) => `Páxina ${number}`,
};

export const lines: Messages["lines"] = {
  label: "Mensaxes",
  position: (position) => `Posición ${position}`,
  private: "Mensaxe privada",
  alias: (alias) => `Alias ${alias}`,
  added: "Nova",
  authorized: "Xa autorizada",
  sourceOnly: "Só ti",
};

export const exposure: Messages["exposure"] = {
  label: "Informe de exposición",
  title: "Información que quedará compartida",
  total: "Mensaxes do tramo",
  shared: "Mensaxes compartidas ou reservadas",
  private: "Mensaxes privadas",
  kept: "Mensaxes conservadas en privado",
  percent: (value) => `${value} %`,
  dates: "Datas de cabeceira compartidas",
  names: "Nomes orixinais de cabeceira compartidos",
  note: "É un reconto de mensaxes, non unha medida de anonimato. Inclúe o autorizado antes e esta proposta; non confirma a recepción. Os nomes, as datas e outros datos escritos dentro do corpo mantéñense.",
};
