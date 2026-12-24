// Carcasa en inglés: cabecera, pie, cubierta, avisos y piezas compartidas.
import type { Catalog } from "../messages";

export const app: Catalog["app"] = {
  brand: "Sealed<accent>Lines</accent>",
  homeLabel: "SealedLines · go to start",
  taglines: {
    source: "Prepare a delivery",
    viewer: "Check a delivery",
  },
  motto: "Share one message. Keep the rest private.",
  zoomIn: "Zoom to {percent}%",
  zoomOut: "Back to {percent}%",
  locked: "Locked",
  unlocked: "Vault open",
  lock: "Lock",
  leaveMode: "Leave mode",
  panic: "Panic wipe",
  language: "Language",
};

export const footer: Catalog["footer"] = {
  summary: "Scope and privacy",
  scope:
    "SealedLines checks consistency with a range that was signed locally. It is not a WhatsApp certificate of authenticity, nor proof of truthfulness or of validity in court. The first key must be compared over another trusted channel. Gaps reveal positions and the size of the range; message bodies can identify people.",
  limits:
    "Encryption protects the vault while it is closed. It does not prevent screenshots, memory copies, forwarding or system backups. A delivery that has already been made cannot be revoked. Files are exchanged by hand over a channel the people involved choose, or as codes shown on one screen to the camera of another device, with no network.",
  status: "SealedLines · No connection while running",
};

export const covered: Catalog["covered"] = {
  title: "View covered",
  body: "Come back to this window to continue. The vault locks after inactivity and on system events.",
  uncover: "Return to this view",
};

export const crash: Catalog["crash"] = {
  body: "The screen has stopped working. Your data is still protected in the vault. Reload to continue.",
  reload: "Reload",
};

export const errors: Catalog["errors"] = {
  rejected: "The operation could not be completed. Open the vault again.",
  locked: "Vault locked. Choose the mode again.",
  zoom: "The size could not be changed. Try again.",
  copy: "Select the identifier and copy it with the keyboard.",
};

export const confirm: Catalog["confirm"] = {
  back: "Back",
  codes: "Show as codes",
  accept: "Confirm",
};

export const pager: Catalog["pager"] = {
  page: "Page {number}",
};

export const lines: Catalog["lines"] = {
  label: "Messages",
  position: "Position {position}",
  private: "Private message",
  alias: "Alias {alias}",
  added: "New",
  authorized: "Already authorised",
  sourceOnly: "Only you",
};

export const exposure: Catalog["exposure"] = {
  label: "Exposure report",
  title: "Information that will be shared",
  total: "Messages in the range",
  shared: "Messages shared or reserved",
  private: "Private messages",
  kept: "Messages kept private",
  // El núcleo escribe el decimal con coma; en inglés va con punto.
  percent: "{value}%",
  header:
    "Nothing from the headers of the original file is shared: neither dates nor names. Each message travels only with its alias and its text.",
  note: "This is a count of messages, not a measure of anonymity. It includes what was authorised before and this proposal; it does not confirm receipt. Names, dates and other details written inside a message body are kept.",
};

export const dialogs: Catalog["dialogs"] = {
  transcript: "Exported conversation",
  exchange: "SealedLines file",
};

export const files: Catalog["files"] = {
  initial: "delivery",
  request: "request",
  grant: "extension",
};
