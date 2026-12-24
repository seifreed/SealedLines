// Pantallas de entrada en inglés: inicio, almacén, expedientes y ejemplo.
import type { Catalog } from "../messages";

export const home: Catalog["home"] = {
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

export const unlock: Catalog["unlock"] = {
  eyebrow: "A separate vault for this mode",
  title: { existing: "Unlock vault", fresh: "Create encrypted vault" },
  advice:
    "Use a long, unique passphrase: at least {minChars} characters and at most {maxBytes} bytes. There is no remote recovery. Copies you send can be read by whoever receives them.",
  phrase: "Vault passphrase",
  confirmation: "Repeat the passphrase",
  submit: { existing: "Unlock", fresh: "Create vault" },
};

export const cases: Catalog["cases"] = {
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

export const demo: Catalog["demo"] = {
  conversation: {
    label: "Fictitious example",
    otherLabel: "Another fictitious recipient",
    first: "The appointment is on Tuesday.",
    second: "I'm going to report the spill.",
    third: "If you do that, don't come back tomorrow.",
  },
  eyebrow: "Fictional example · in memory only",
  title: {
    decision: "The source decides about the context",
    reading: "Check and ask for context",
  },
  stages: {
    delivered: "Only {delivered} has been shared. What does “that” refer to?",
    requested: {
      one: "{delivered} is already authorised. The proposal is to add only {requested}; {withheld} stays private.",
      other:
        "{delivered} is already authorised. The proposal is to add only {requested}; {withheld} stay private.",
    },
    granted: {
      one: "Message {requested} matches the initial receipt. Position {withheld} is still private.",
      other:
        "Message {requested} matches the initial receipt. Positions {withheld} are still private.",
    },
  },
  reading: "Reading the example",
  receipt: "Receipt identifier: {id}",
  recipient: "See exactly what information the recipient knows",
  filesLabel: "Files known to the recipient",
  filesNote:
    "These are the complete example files known to the recipient, including their local request. Gaps are receipt positions and include padding: they reveal neither how many messages the range has nor where it starts. They include neither names nor header dates. Visible message bodies can identify people.",
  file: "Fictional file {number}",
  request: "Ask for the previous one: {position}",
  deny: "Deny without replying",
  approve: "Share only {position}",
  tampered: "Check a modified copy",
  otherReceipt: "Try to continue with another receipt",
  backToReading: "Back to the valid reading",
  restart: "Restart example",
  leave: "Leave example",
};
