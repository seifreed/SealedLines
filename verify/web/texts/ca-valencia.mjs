// Valenciano. Mismas claves que el castellano (`es.mjs`) y la terminología de `ui/src/i18n/ca-valencia/`.

/** @import { Texts } from "./es.mjs" */

/** @type {Texts} */
const caValencia = {
  language: "Idioma",
  noscript:
    "Esta pàgina necessita JavaScript per a comprovar el rebut. No fa servir la xarxa.",
  cannotRun:
    "Este navegador no pot executar el verificador. Obri este fitxer amb una versió recent del Firefox, el Chrome, l'Edge o el Safari, o comprova el rebut amb el verificador de línia d'ordres.",
  title: "Comprova un rebut de SealedLines",
  lead: "Comprova ací el fitxer que t'han enviat. No cal instal·lar res.",
  offline:
    "Esta pàgina funciona sense connexió: el fitxer no ix del teu equip i no s'envia a cap lloc.",
  unsupported:
    "Este navegador no pot comprovar rebuts. Obri este fitxer amb una versió recent del Firefox, el Chrome, l'Edge o el Safari.",
  step1: "Tria el fitxer",
  step2: "Comprova",
  step3: "Llig el resultat",
  initialLabel: "Fitxer que has rebut (.slines)",
  dropHint: "També el pots arrossegar i soltar ací.",
  chosen: "Fitxer triat: {name}",
  chosenAmongSeveral:
    "Fitxer triat: {name}. Has soltat diversos fitxers: només s'ha pres este i els altres no s'han llegit.",
  moreSummary: "També tinc una ampliació o una referència per a acarar",
  moreHelp:
    "Si després vas demanar més context, afig la petició que vas enviar i l'ampliació que vas rebre. Fan falta totes dues.",
  requestLabel: "Petició que vas enviar (.slines)",
  grantLabel: "Ampliació que vas rebre (.slines)",
  expectedLabel: "Referència del rebut que et van donar per un altre mitjà",
  expectedHelp:
    "Si qui et va enviar el fitxer et va dictar o et va mostrar la referència en persona o per un altre canal, escriu-la per a acarar-la.",
  check: "Comprova",
  checking: "S'està comprovant…",
  reset: "Torna a començar",
  noResult: "Encara no has comprovat cap fitxer.",
  validTitle: "Vàlid",
  validText:
    "Les signatures són correctes i el que es mostra coincidix exactament amb el que es va signar.",
  invalidTitle: "No vàlid",
  invalidText:
    "El fitxer no supera la comprovació. No et fies del seu contingut.",
  failedTitle: "No s'ha pogut comprovar",
  failedText: "La comprovació no ha acabat. No és un resultat sobre el rebut.",
  noContent: "No es mostra cap contingut.",
  errorCode: "Codi: {code}",
  errorFile: "Fitxer: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["el fitxer que has rebut", "la petició", "l'ampliació"],
  detailsTitle: "Dades del rebut",
  format: "Format",
  receiptId: "Referència del rebut",
  comparison: "Acarament de la referència",
  comparisonPending:
    "Pendent: no has indicat cap referència amb què comparar-la.",
  comparisonMatch: "Coincidix amb la referència que has escrit.",
  signerTitle: "Qui signa",
  signerText:
    "El fitxer porta la seua pròpia clau pública: la signatura demostra que tot prové de qui va crear este rebut, no qui és eixa persona. Per a saber-ho, acara la referència del rebut amb la que et done eixa persona per un altre mitjà.",
  linesTitle: "Missatges i buits",
  revealedOne: "Es revela 1 missatge.",
  revealedMany: "Es revelen {n} missatges.",
  privateOne: "1 posició no es revela.",
  privateMany: "{n} posicions no es revelen.",
  showText: "Mostra els missatges revelats",
  hideText: "Amaga els missatges revelats",
  position: "Posició {n}",
  revealed: "Missatge revelat",
  hiddenUntilShown: "Missatge revelat (text amagat)",
  gapOne: "Posició {from}: no revelada",
  gapMany: "Posicions {from} a {to}: no revelades",
  noticesTitle: "Què vol dir i què no",
  scope:
    "Vàlid vol dir que el fitxer és coherent amb el que es va signar. No és un certificat d'autenticitat de WhatsApp: no acredita qui va escriure els missatges, la identitat de ningú, les dates, l'origen ni que el xat siga complet.",
  gaps: "Els buits són missatges que qui envia ha decidit no revelar. No es pot saber què diuen.",
  padding:
    "Format 2: el nombre de posicions és una mida fixa i una posició no revelada pot ser farciment sense missatge. No indica quants missatges té la conversa.",
  errors: {
    E_USAGE:
      "Per a comprovar una ampliació fan falta els dos fitxers: la petició i l'ampliació.",
    E_READ: "No s'ha pogut llegir el fitxer. Torna'l a triar.",
    E_SIZE: "El fitxer és buit o és massa gran per a ser un rebut.",
    E_ENCODING: "El fitxer no és text vàlid. Pot estar fet malbé.",
    E_JSON: "El fitxer no té el format d'un rebut. Pot estar fet malbé.",
    E_SCHEMA:
      "El fitxer no té l'estructura d'un rebut de SealedLines o és d'una versió que esta pàgina no coneix.",
    E_KIND:
      "El fitxer no és del tipus esperat en eixe lloc. Comprova que has posat cada fitxer en la seua casella.",
    E_KEY: "La clau pública que porta el fitxer no és vàlida.",
    E_OUTER_SIGNATURE:
      "La signatura del lliurament no és correcta: el fitxer s'ha modificat o està fet malbé.",
    E_RECEIPT_SIGNATURE:
      "La signatura del rebut no és correcta: el fitxer s'ha modificat o està fet malbé.",
    E_PROFILE: "El contingut signat no complix les regles del format.",
    E_RECEIPT_ID: "La referència declarada no correspon al rebut que conté.",
    E_SD_JWT:
      "El que es revela no correspon al que es va signar: el fitxer s'ha modificat.",
    E_DISCLOSURE: "Un missatge revelat no és vàlid o està repetit.",
    E_POSITION:
      "Les posicions declarades no coincidixen amb les revelades, o la petició demana una posició que ja estava revelada.",
    E_CHAIN: "La petició o l'ampliació pertanyen a un altre rebut.",
    E_REQUEST_MISMATCH: "L'ampliació no respon a eixa petició.",
    E_RECEIPT_MISMATCH:
      "La referència del rebut no coincidix amb la que has escrit. Pot ser que no siga el rebut que esperaves.",
    E_SCHEMAS_UNAVAILABLE:
      "Esta pàgina està incompleta. Torna-la a descarregar.",
    E_DEPENDENCIES: "Esta pàgina està incompleta. Torna-la a descarregar.",
    E_INTERNAL: "Hi ha hagut una fallada inesperada en la pàgina.",
  },
};

export default caValencia;
