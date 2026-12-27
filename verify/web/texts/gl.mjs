// Gallego. Mismas claves que el castellano (`es.mjs`) y la terminología de `ui/src/i18n/gl/`.

/** @import { Texts } from "./es.mjs" */

/** @type {Texts} */
const gl = {
  language: "Idioma",
  noscript:
    "Esta páxina necesita JavaScript para comprobar o recibo. Non usa a rede.",
  cannotRun:
    "Este navegador non pode executar o verificador. Abre este ficheiro cunha versión recente de Firefox, Chrome, Edge ou Safari, ou comproba o recibo co verificador de liña de ordes.",
  title: "Comprobar un recibo de SealedLines",
  lead: "Comproba aquí o ficheiro que che enviaron. Non fai falta instalar nada.",
  offline:
    "Esta páxina funciona sen conexión: o ficheiro non sae do teu equipo e non se envía a ningures.",
  unsupported:
    "Este navegador non pode comprobar recibos. Abre este ficheiro cunha versión recente de Firefox, Chrome, Edge ou Safari.",
  step1: "Elixe o ficheiro",
  step2: "Comproba",
  step3: "Le o resultado",
  initialLabel: "Ficheiro recibido (.slines)",
  dropHint: "Tamén o podes arrastrar e soltar aquí.",
  chosen: "Ficheiro elixido: {name}",
  chosenAmongSeveral:
    "Ficheiro elixido: {name}. Soltaches varios ficheiros: só se tomou este e os demais non se leron.",
  moreSummary: "Teño tamén unha ampliación ou unha referencia para cotexar",
  moreHelp:
    "Se despois pediches máis contexto, engade a petición que enviaches e a ampliación que recibiches. Fan falta as dúas.",
  requestLabel: "Petición que enviaches (.slines)",
  grantLabel: "Ampliación que recibiches (.slines)",
  expectedLabel: "Referencia do recibo que che deron por outro medio",
  expectedHelp:
    "Se quen che enviou o ficheiro che ditou ou che amosou a referencia en persoa ou por outra canle, escríbea para cotexala.",
  check: "Comprobar",
  checking: "Comprobando…",
  reset: "Comezar de novo",
  noResult: "Aínda non comprobaches ningún ficheiro.",
  validTitle: "Válido",
  validText:
    "As sinaturas son correctas e o que se amosa coincide exactamente co que se asinou.",
  invalidTitle: "Non válido",
  invalidText:
    "O ficheiro non supera a comprobación. Non te fíes do seu contido.",
  failedTitle: "Non se puido comprobar",
  failedText: "A comprobación non rematou. Non é un resultado sobre o recibo.",
  noContent: "Non se amosa contido.",
  errorCode: "Código: {code}",
  errorFile: "Ficheiro: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["o ficheiro recibido", "a petición", "a ampliación"],
  detailsTitle: "Datos do recibo",
  format: "Formato",
  receiptId: "Referencia do recibo",
  comparison: "Cotexo da referencia",
  comparisonPending:
    "Pendente: non indicaches ningunha referencia coa que comparala.",
  comparisonMatch: "Coincide coa referencia que escribiches.",
  signerTitle: "Quen asina",
  signerText:
    "O ficheiro trae a súa propia clave pública: a sinatura demostra que todo procede de quen creou este recibo, non quen é esa persoa. Para sabelo, compara a referencia do recibo coa que che dea esa persoa por outro medio.",
  linesTitle: "Mensaxes e ocos",
  revealedOne: "Revélase 1 mensaxe.",
  revealedMany: "Revélanse {n} mensaxes.",
  privateOne: "1 posición non se revela.",
  privateMany: "{n} posicións non se revelan.",
  showText: "Amosar as mensaxes reveladas",
  hideText: "Agochar as mensaxes reveladas",
  position: "Posición {n}",
  revealed: "Mensaxe revelada",
  hiddenUntilShown: "Mensaxe revelada (texto agochado)",
  gapOne: "Posición {from}: non revelada",
  gapMany: "Posicións {from} a {to}: non reveladas",
  noticesTitle: "Que significa e que non",
  scope:
    "Válido quere dicir que o ficheiro é coherente co que se asinou. Non é un certificado de autenticidade de WhatsApp: non acredita quen escribiu as mensaxes, a identidade de ninguén, as datas, a orixe nin que o chat estea completo.",
  gaps: "Os ocos son mensaxes que quen envía decidiu non revelar. Non se pode saber que din.",
  padding:
    "Formato 2: o número de posicións é un tamaño fixo e unha posición non revelada pode ser recheo sen mensaxe. Non indica cantas mensaxes ten a conversa.",
  errors: {
    E_USAGE:
      "Para comprobar unha ampliación fan falta os dous ficheiros: a petición e a ampliación.",
    E_READ: "Non se puido ler o ficheiro. Vólveo elixir.",
    E_SIZE: "O ficheiro está baleiro ou é demasiado grande para ser un recibo.",
    E_ENCODING: "O ficheiro non é texto válido. Pode estar danado.",
    E_JSON: "O ficheiro non ten o formato dun recibo. Pode estar danado.",
    E_SCHEMA:
      "O ficheiro non ten a estrutura dun recibo de SealedLines ou é dunha versión que esta páxina non coñece.",
    E_KIND:
      "O ficheiro non é do tipo esperado nese lugar. Comproba que puxeches cada ficheiro no seu sitio.",
    E_KEY: "A clave pública que trae o ficheiro non é válida.",
    E_OUTER_SIGNATURE:
      "A sinatura da entrega non é correcta: o ficheiro modificouse ou está danado.",
    E_RECEIPT_SIGNATURE:
      "A sinatura do recibo non é correcta: o ficheiro modificouse ou está danado.",
    E_PROFILE: "O contido asinado non cumpre as regras do formato.",
    E_RECEIPT_ID:
      "A referencia declarada non corresponde ao recibo que contén.",
    E_SD_JWT: "O revelado non corresponde ao asinado: o ficheiro modificouse.",
    E_DISCLOSURE: "Unha mensaxe revelada non é válida ou está repetida.",
    E_POSITION:
      "As posicións declaradas non coinciden coas reveladas, ou a petición pide unha posición que xa estaba revelada.",
    E_CHAIN: "A petición ou a ampliación pertencen a outro recibo.",
    E_REQUEST_MISMATCH: "A ampliación non responde a esa petición.",
    E_RECEIPT_MISMATCH:
      "A referencia do recibo non coincide coa que escribiches. Pode non ser o recibo que agardabas.",
    E_SCHEMAS_UNAVAILABLE: "Esta páxina está incompleta. Vólvea descargar.",
    E_DEPENDENCIES: "Esta páxina está incompleta. Vólvea descargar.",
    E_INTERNAL: "Produciuse un fallo inesperado na páxina.",
  },
};

export default gl;
