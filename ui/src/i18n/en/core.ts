// Textos del núcleo en inglés. Cada clave traduce la entrada de `es/core.ts`
// que el núcleo envía en castellano; los huecos `{nombre}` se conservan.
import type { Messages } from "../messages";

const notices: Messages["core"]["notices"] = {
  locked: "Vault locked. Drafts have been discarded",
  vaultOpen: "Vault open. The passphrase has no remote recovery",
  caseRemoved:
    "Case file deleted from this vault only. Shared copies remain outside your control",
  exportCancelled: "Cancelled. No file has been created",
  requestDenied:
    "Request denied on this device only. No reply has been created",
  fileWritten:
    "File created. Send it over a private channel. This does not confirm receipt",
  filePending:
    "The file may have been saved. You can repeat the export from the outputs",
  deliveryVerified:
    "The signature matches the included key. You have not yet compared the receipt with the source",
  grantVerified: "Message {position} matches the initial receipt",
  alreadyVerified:
    "It had already been checked. The case file has not been changed",
  codesShown:
    "Show these codes to the camera of the other device. No file has been written and this does not confirm receipt",
  codesWithdrawn:
    "Codes withdrawn. The output is still available in this case file; showing it does not confirm receipt",
  scanStarted:
    "Point the camera at the codes on the other device. Images are not stored",
  scanCancelled: "Reading cancelled. The camera has been closed",
  scanDone: "Codes read. The camera has been closed",
  duressSaved:
    "Duress phrase saved. If someone forces you to open this mode, type it instead of your own",
  duressCleared: "This mode no longer has a duress phrase",
  demoStarted: "Fictional conversation in memory. It is not saved or exported",
  demoOtherReceipt:
    "The verifier rejected the other receipt. The last valid reading and its reference are kept",
  demoTampered:
    "The verifier rejected the modified copy. The last valid reading is kept. Changes made before the first signature are outside this check",
  demoGranted:
    "The extension keeps the same initial receipt. Only {position} is added",
  demoDenied:
    "Local decision by the source: no reply has been created. Message {position} is still private",
};

const failures: Messages["core"]["failures"] = {
  noMode: "Choose a mode",
  otherMode: "This operation belongs to the other mode",
  unlockFirst: "Unlock the vault",
  lockFirst: "Lock the vault before opening another",
  noImport: "Import a conversation",
  noDemo: "Open the fictional example",
  noCase: "Open a case file",
  noRange: "Prepare a range",
  noCodes: "There are no codes on screen",
  reviewRange: "Review the range",
  reviewSelection: "Review the selection again",
  reviewDraft: "Check the recipient label and choose at least one message",
  labelTaken:
    "There is already a case file with that label. Use a different one for this recipient",
  reviewRequest: "Review the request",
  reviewDelivery: "Review the delivery",
  wrongPreview: "The view does not correspond to this decision",
  reopenScanner: "Open the code reader again",
  pageOutOfRange: "Page out of range",
  unreadableFile: "Incompatible or unreadable file",
  onlyRequests: "Only requests can be opened in this mode",
  onlyDeliveries: "Only deliveries or extensions can be opened in this mode",
  repeatPhrase: "Repeat the passphrase to create the vault",
  confirmWipe: "Confirm the wipe to continue",
  directory: "The private directory cannot be prepared",
  phrasePolicy:
    "Check the passphrase and its confirmation ({min} characters to {max} bytes)",
  demoNoRequest: "Request missing",
  demoNoDelivery: "Delivery missing",
  demoPrepare: "The example could not be prepared",
  demoNotGranted: "Authorise the fictional context first",
  demoVerifier: "The trial did not keep the valid reading",
  format: "This delivery cannot be read",
  version: "Format from another version",
  limit: "The file exceeds the allowed limit",
  profile: "The profile could not be checked",
  internal: "The delivery could not be generated. Nothing has been created",
  signature: "The delivery could not be verified",
  unknownReceipt: "The initial delivery for this case is missing",
  receiptConflict: "The reference differs from the one you keep",
  compareMismatch: "The identifiers do not match. Confirm it with the source",
  requestMismatch: "There is no pending request that matches this message",
  alreadyExposed: "That position is already authorised in this case file",
  consentRequired: "Confirm that the whole range will become visible",
  filler: "That position is padding: there is no message to share",
  importInput: "That file could not be opened. Choose a conversation file",
  importSize:
    "The file exceeds the maximum size of {size} MiB. No part of it has been read",
  importEncoding: "The file is not readable UTF-8 text",
  importHeader: "The file does not have the format of an exported conversation",
  importCount: "The file has more than {count} records",
  importRange:
    "Choose a continuous range of {min} to {max} messages within the file",
  importBarrier:
    "The range crosses an event, an attachment or an unsuitable message. Choose other ends",
  importParticipants:
    "The range has more than {count} participants. Choose a smaller one",
  importReview: "The review has changed. Review the range again",
  importDateOrder:
    "First say whether the dates in the file start with the day or the month",
  importJson: "The file is not the export of a Telegram chat",
  codesEmpty: "There is nothing to show as codes",
  codesTooLarge: "This output is too large to show as codes. Save it as a file",
  codesFrame: "That code does not belong to a SealedLines exchange",
  codesVersion:
    "The codes use a format from another version. Use the exchange by file",
  codesForeign:
    "That code belongs to another transfer. Cancel the reading and start again",
  codesDigest:
    "The codes read do not form an intact transfer. The reading starts again",
  codesImage: "The camera image could not be read",
  vaultExists: "The vault already exists. It has not been replaced",
  vaultUnopenable: "The vault cannot be opened",
  vaultEngine: "Local encryption is not available",
  vaultMode: "The vault belongs to another mode",
  vaultBusy: "The vault is open in another session",
  vaultWrite: "The operation could not be saved",
  vaultWipe:
    "The wipe could not be completed. The vault may still be on this device. Try again",
  vaultWipeResidue:
    "The vault can no longer be opened, but some files remain in the data folder. Try again or delete them by hand",
  duressCurrent: "The current vault passphrase is not correct",
  duressSame: "The duress phrase must be different from the vault passphrase",
  duressWrite: "The change could not be saved. Nothing has been modified",
  bridgeWindow: "Unauthorised window",
  bridgeTask: "The operation could not be completed",
  bridgeRestart: "Restart the application",
  bridgeMonitor: "System lock monitoring is not available",
};

const warnings: Messages["core"]["warnings"] = {
  continuation: "Message with continuation lines: check its boundaries",
  ambiguousDate: "Ambiguous date: you set the order of day and month",
  clockBackwards: "The time goes backwards: the order of the TXT is kept",
  delimiters: "Several delimiters: confirm where the body begins",
  invisible: "There are invisible or bidirectional characters",
  similarLabels: "There are similar labels: participants are not merged",
  edited: "Edited message: the exported text is kept, with its mark",
  forwarded: "Forwarded message: the alias is that of whoever forwarded it",
};

const labels: Messages["core"]["labels"] = {
  receipt: "Receipt {short}…",
};

export const core: Messages["core"] = { notices, failures, warnings, labels };
