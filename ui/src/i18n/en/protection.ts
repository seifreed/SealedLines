// Diálogos de protección en inglés: borrado de pánico y frase de coacción.
import type { Catalog } from "../messages";

export const panic: Catalog["panic"] = {
  title: "Panic wipe",
  scope:
    "You are about to destroy the encrypted vaults on this device: case files, signing keys, requests and pending outputs. The passphrase is not needed.",
  warning:
    "This cannot be undone and there is no copy. You will lose the ability to extend the deliveries you have already made. Files that other people already have are not erased.",
  aftermath:
    "When it finishes, the application returns to the start screen with no messages, as if freshly installed. This is a reasonable wipe, not a forensic one: backups, system snapshots or remnants on the disk may remain.",
  understood: "I understand it will be erased for good.",
  cancel: "Go back without erasing",
  current: {
    source: "Erase only “Prepare a delivery”",
    viewer: "Erase only “Check a delivery”",
  },
  all: "Erase both vaults",
};

export const duress: Catalog["duress"] = {
  title: "Duress phrase",
  purpose:
    "This is a second phrase for when someone forces you to open the application. If you type it instead of your own when unlocking this mode, the vaults of both modes are destroyed and an empty one opens, as on a fresh install.",
  warning:
    "There is no warning and no way back: whoever types it, including you by mistake, erases everything. It does not protect against someone who has already copied the vault or knows your real passphrase.",
  secrecy:
    "The application does not show whether one is already saved, so that someone watching your screen cannot tell either. Saving another replaces the previous one. It applies to this mode only.",
  current: "Your current passphrase for this vault",
  phrase: "Duress phrase (different from your own)",
  confirmation: "Repeat the duress phrase",
  cancel: "Back",
  clear: "Remove the duress phrase",
  clearBody:
    "If this mode has a duress phrase, it will stop working: typing it when unlocking will no longer erase anything. The application does not show whether there was one.",
  save: "Save duress phrase",
};
