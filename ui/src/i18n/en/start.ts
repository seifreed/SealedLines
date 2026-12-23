// Pantallas de entrada en inglés: inicio, almacén, expedientes y ejemplo.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("en");
const list = listFor("en");

export const home: Messages["home"] = {
  eyebrow: "Privacy, position by position",
  title: "Give the context.{break}Keep your privacy.",
  intro:
    "Share a reviewed range and reveal only the messages you authorise. Everything happens on this device.",
  source: {
    title: "Prepare a delivery",
    detail: "Import, review and decide what to share.",
  },
  viewer: {
    title: "Check a delivery",
    detail: "Keep the receipt and ask for context.",
  },
  demo: "Try it with a fictional conversation",
  promise: "No accounts, no syncing, no automatic sending.",
};

export const unlock: Messages["unlock"] = {
  eyebrow: "A separate vault for this mode",
  title: { existing: "Unlock vault", fresh: "Create encrypted vault" },
  advice: (minChars, maxBytes) =>
    `Use a long, unique passphrase: at least ${minChars} characters and at most ${maxBytes} bytes. There is no remote recovery. Copies you send can be read by whoever receives them.`,
  phrase: "Vault passphrase",
  confirmation: "Repeat the passphrase",
  submit: { existing: "Unlock", fresh: "Create vault" },
};

export const cases: Messages["cases"] = {
  title: "Your case files",
  import: "Import conversation",
  open: {
    source: "Open request",
    viewer: "Open delivery or extension",
  },
  scan: "Read with the camera",
  duress: "Duress phrase",
  empty: "There are no case files on this page.",
  previous: "Previous page",
  next: "Next page",
};

export const demo: Messages["demo"] = {
  eyebrow: "Fictional example · in memory only",
  title: {
    decision: "The source decides about the context",
    reading: "Check and ask for context",
  },
  stages: {
    delivered: ({ delivered }) =>
      `Only ${delivered} has been shared. What does “that” refer to?`,
    requested: ({ delivered, requested, withheld }) =>
      `${delivered} is already authorised. The proposal is to add only ${requested}; ${plural(withheld.length, { one: `${list(withheld)} stays private`, other: `${list(withheld)} stay private` })}.`,
    granted: ({ requested, withheld }) =>
      `Message ${requested} matches the initial receipt. ${plural(withheld.length, { one: `Position ${list(withheld)} is still private`, other: `Positions ${list(withheld)} are still private` })}.`,
  },
  reading: "Reading the example",
  receipt: "Receipt identifier: {id}",
  recipient: "See exactly what information the recipient knows",
  filesLabel: "Files known to the recipient",
  filesNote:
    "These are the complete example files known to the recipient, including their local request. Gaps are receipt positions and include padding: they reveal neither how many messages the range has nor where it starts. They include neither names nor header dates. Visible message bodies can identify people.",
  file: (number) => `Fictional file ${number}`,
  request: (position) => `Ask for the previous one: ${position}`,
  deny: "Deny without replying",
  approve: (position) => `Share only ${position}`,
  tampered: "Check a modified copy",
  otherReceipt: "Try to continue with another receipt",
  backToReading: "Back to the valid reading",
  restart: "Restart example",
  leave: "Leave example",
};
