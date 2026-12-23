// Expediente y revisión previa a una salida, en inglés.
import { listFor } from "../list";
import type { Messages } from "../messages";
import { pluralFor } from "../plural";

const plural = pluralFor("en");
const list = listFor("en");

export const caseFile: Messages["caseFile"] = {
  eyebrow: {
    source: "Only you · source case file",
    viewer: "Reading tied to the receipt",
  },
  untitled: "Stored delivery",
  open: { source: "Open request", viewer: "Open extension" },
  scan: "Read with the camera",
  checked: {
    summary: "What has been checked",
    scope:
      "The signature ties the visible positions to the range signed by this local key. It does not vouch for origin, authorship, real dates, truthfulness or WhatsApp authenticity.",
    identifier: "Full identifier",
    channel:
      "Compare it over another trusted channel. No service is consulted.",
    copy: "Copy identifier",
  },
  comparison: {
    label: "Comparison status",
    results: {
      pendiente:
        "The message matches the receipt. The identifier still has to be compared with the source.",
      cotejado: "The identifier matches the one you entered.",
      discrepancia:
        "The identifiers do not match. Requests and extensions have been paused.",
    },
    authorship:
      "This does not vouch for who wrote the message or whether the original chat was complete.",
    channel:
      "Compare the full identifier over another trusted channel. A match does not by itself identify a person.",
    state: "Comparison status: {state}",
    states: {
      pendiente: "pending",
      cotejado: "compared",
      discrepancia: "mismatch",
    },
    received: "Identifier received over another channel",
    submit: "Compare",
  },
  reading: {
    source: "Only you: full range",
    viewer: "Positions in the range",
  },
  request: {
    message: (position) => `Message ${position}`,
    ask: "Ask for this message",
    title: (position) => `Ask for message ${position}`,
    body: "A request will be created with no text, aliases or contact details. Pass it on to the source yourself. “Confirm” saves a file; you can also show it as codes to the source’s camera.",
  },
  previous: {
    context: (position) => `Context of ${position}`,
    ask: "Ask for the previous one",
    title: (position) => `Ask for the one before ${position}`,
    body: "Only the adjacent previous position will be requested. “Confirm” saves a file; you can also show it as codes to the source’s camera.",
    start: "This is the start of the range.",
    visible: "The previous one is already visible.",
  },
  authorized: {
    title: "Already authorised or reserved for export",
    count: (authorized, total) =>
      `${authorized} of ${plural(total, {
        one: `${total} position`,
        other: `${total} positions`,
      })}. Writing locally does not confirm receipt.`,
    label: "Authorised so far",
    shareAgain: "Share with someone else",
    shareAgainNote: "It will create another case file, key and receipt.",
  },
  requests: {
    title: "Local requests",
    states: {
      satisfecha: "fulfilled",
      pendiente: "pending",
      cancelada: "cancelled",
    },
    row: (position, state) => `Message ${position} · ${state}`,
    cancel: "Cancel request",
    cancelBody:
      "A reply will not be incorporated until this same request is reactivated.",
    reactivate: "Reactivate request",
    reactivateBody:
      "The original identifier is kept. You will be able to import its reply again.",
  },
  operations: {
    title: "Outputs from this device",
    empty: "There are no files of your own to recover.",
    initial: {
      written: "Initial delivery · Written locally",
      pending: "Initial delivery · Waiting to be retried",
    },
    other: {
      written: (operation) => `Operation ${operation} · Written locally`,
      pending: (operation) => `Operation ${operation} · Waiting to be retried`,
    },
    retry: "Review and repeat export",
  },
  remove: "Delete local case file",
  removeBody:
    "Copies already shared cannot be withdrawn. If you delete the source case file, you will not be able to extend it.",
};

export const preview: Messages["preview"] = {
  eyebrow: {
    delivery: "Verified summary · no content until you save",
    outgoing: "Review before sharing",
  },
  positions: (positions) => list(positions),
  title: {
    grant: (positions) => `Share only ${positions}`,
    delivery: "Keep this delivery",
    outgoing: "What they will be able to read",
  },
  summary: {
    labelled: (count) =>
      `Intended recipient according to your label: {label}. ${plural(count, {
        one: "Position",
        other: "Positions",
      })}: {positions}.`,
    plain: (positions, count) =>
      `${plural(count, { one: "Position", other: "Positions" })}: ${positions}.`,
  },
  unproven: "This request does not prove identity. Check who sent it to you.",
  denied:
    "You had already denied this position. The earlier decision does not authorise it.",
  output: "This output only",
  cumulative: "Total after authorising",
  bodies:
    "Names and phone numbers written inside a message body are kept. Whoever has the file will be able to read it and forward it. Send it over a private channel and check the destination.",
  confirmAll: "I confirm that the whole range will become visible.",
  cancel: "Cancel and go back",
  deny: "Deny without replying",
  accept: {
    delivery: "Save and show messages",
    outgoing: "Confirm and choose where to save",
  },
  codes: "Show as codes",
};
