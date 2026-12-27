// English. Mismas claves que el castellano (`es.mjs`) y la terminología de `ui/src/i18n/en/`.

/** @import { Texts } from "./es.mjs" */

/** @type {Texts} */
const en = {
  language: "Language",
  noscript:
    "This page needs JavaScript to check the receipt. It does not use the network.",
  cannotRun:
    "This browser cannot run the verifier. Open this file with a recent version of Firefox, Chrome, Edge or Safari, or check the receipt with the command-line verifier.",
  title: "Check a SealedLines receipt",
  lead: "Check the file you have been sent here. There is nothing to install.",
  offline:
    "This page works offline: the file does not leave your device and is not sent anywhere.",
  unsupported:
    "This browser cannot check receipts. Open this file with a recent version of Firefox, Chrome, Edge or Safari.",
  step1: "Choose the file",
  step2: "Check",
  step3: "Read the result",
  initialLabel: "File you received (.slines)",
  dropHint: "You can also drag it and drop it here.",
  chosen: "File chosen: {name}",
  chosenAmongSeveral:
    "File chosen: {name}. You dropped several files: only this one was taken and the others were not read.",
  moreSummary: "I also have an extension or a reference to compare",
  moreHelp:
    "If you asked for more context afterwards, add the request you sent and the extension you received. Both are needed.",
  requestLabel: "Request you sent (.slines)",
  grantLabel: "Extension you received (.slines)",
  expectedLabel: "Receipt reference you were given by another means",
  expectedHelp:
    "If whoever sent you the file read out the reference or showed it to you in person or over another channel, type it here to compare it.",
  check: "Check",
  checking: "Checking…",
  reset: "Start again",
  noResult: "You have not checked any file yet.",
  validTitle: "Valid",
  validText:
    "The signatures are correct and what is shown matches exactly what was signed.",
  invalidTitle: "Not valid",
  invalidText: "The file does not pass the check. Do not trust its content.",
  failedTitle: "Could not be checked",
  failedText:
    "The check did not finish. This is not a result about the receipt.",
  noContent: "No content is shown.",
  errorCode: "Code: {code}",
  errorFile: "File: {file}",
  /** Por orden: archivo inicial, petición y ampliación. */
  files: ["the file you received", "the request", "the extension"],
  detailsTitle: "Receipt details",
  format: "Format",
  receiptId: "Receipt reference",
  comparison: "Reference comparison",
  comparisonPending:
    "Pending: you have not given any reference to compare it with.",
  comparisonMatch: "It matches the reference you typed.",
  signerTitle: "Who signs",
  signerText:
    "The file carries its own public key: the signature shows that everything comes from whoever created this receipt, not who that person is. To find out, compare the receipt reference with the one that person gives you by another means.",
  linesTitle: "Messages and gaps",
  revealedOne: "1 message is revealed.",
  revealedMany: "{n} messages are revealed.",
  privateOne: "1 position is not revealed.",
  privateMany: "{n} positions are not revealed.",
  showText: "Show the revealed messages",
  hideText: "Hide the revealed messages",
  position: "Position {n}",
  revealed: "Revealed message",
  hiddenUntilShown: "Revealed message (text hidden)",
  gapOne: "Position {from}: not revealed",
  gapMany: "Positions {from} to {to}: not revealed",
  noticesTitle: "What it means and what it does not",
  scope:
    "Valid means the file is consistent with what was signed. It is not a WhatsApp certificate of authenticity: it does not vouch for who wrote the messages, anyone’s identity, the dates, the origin or that the chat is complete.",
  gaps: "Gaps are messages the sender has chosen not to reveal. There is no way to know what they say.",
  padding:
    "Format 2: the number of positions is a fixed size and a position that is not revealed may be padding with no message. It does not tell you how many messages the conversation has.",
  errors: {
    E_USAGE:
      "Checking an extension needs both files: the request and the extension.",
    E_READ: "The file could not be read. Choose it again.",
    E_SIZE: "The file is empty or too large to be a receipt.",
    E_ENCODING: "The file is not valid text. It may be damaged.",
    E_JSON:
      "The file does not have the format of a receipt. It may be damaged.",
    E_SCHEMA:
      "The file does not have the structure of a SealedLines receipt, or it is from a version this page does not know.",
    E_KIND:
      "The file is not of the type expected in that place. Check that you have put each file in its own box.",
    E_KEY: "The public key carried by the file is not valid.",
    E_OUTER_SIGNATURE:
      "The delivery signature is not correct: the file has been modified or is damaged.",
    E_RECEIPT_SIGNATURE:
      "The receipt signature is not correct: the file has been modified or is damaged.",
    E_PROFILE: "The signed content does not follow the rules of the format.",
    E_RECEIPT_ID:
      "The declared reference does not correspond to the receipt it contains.",
    E_SD_JWT:
      "What is revealed does not correspond to what was signed: the file has been modified.",
    E_DISCLOSURE: "A revealed message is not valid or is repeated.",
    E_POSITION:
      "The declared positions do not match the revealed ones, or the request asks for a position that was already revealed.",
    E_CHAIN: "The request or the extension belongs to another receipt.",
    E_REQUEST_MISMATCH: "The extension does not answer that request.",
    E_RECEIPT_MISMATCH:
      "The receipt reference does not match the one you typed. It may not be the receipt you were expecting.",
    E_SCHEMAS_UNAVAILABLE: "This page is incomplete. Download it again.",
    E_DEPENDENCIES: "This page is incomplete. Download it again.",
    E_INTERNAL: "An unexpected failure occurred in the page.",
  },
};

export default en;
