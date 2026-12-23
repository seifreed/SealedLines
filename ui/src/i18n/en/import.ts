// Importación en inglés: ayuda de lectura, revisión, tramo y borrador.
import type { Messages } from "../messages";
import { numbersFor } from "../number";
import { pluralFor } from "../plural";

const plural = pluralFor("en");
const numbers = numbersFor("en", ",");

export const importHelp: Messages["importHelp"] = {
  title: "We could not read this file",
  reasons: {
    input: () =>
      "That file cannot be opened as a conversation. It may be a folder, a compressed file or a different kind of file.",
    encoding: () =>
      "The file does not contain text we can read. It may have been opened and saved with another program after it was exported.",
    header: () =>
      "We do not recognise this file as a conversation exported from WhatsApp. Its lines do not start with the date, the time and the name as they do in an export.",
    json: () =>
      "We do not recognise this file as a chat exported from Telegram. It has to be the result.json file of a single chat, not of the whole account.",
    size: ({ maxBytes }) =>
      `The file is larger than ${numbers.megabytes(maxBytes)} MB. We have not read just a part of it: nothing has been read.`,
    count: ({ maxRecords }) =>
      `The conversation has more than ${numbers.integer(maxRecords)} messages. We have not read just a part of it: nothing has been read.`,
  },
  expectedTitle: "Which file we expected",
  expected:
    "The text file (ending in .txt) that WhatsApp creates with “Export chat”, or the result.json file that Telegram Desktop creates when you export a chat. If WhatsApp gave you a compressed file (.zip), open it first and choose the .txt inside.",
  whatsappTitle: "How to export the chat from WhatsApp",
  whatsapp: [
    "Open the chat on your phone.",
    "On Android, tap the three dots, then “More” and “Export chat”. On iPhone, tap the name of the contact or group and scroll down to “Export chat”.",
    "When it asks, choose the option without media: only the text is needed.",
    "Save the file on this computer and press “Import conversation” again.",
  ],
  telegramTitle: "How to export the chat from Telegram Desktop",
  telegram: [
    "Open the chat, press the three dots and choose “Export chat history”.",
    "Untick photos, videos and other files and choose the “JSON” format.",
    "Choose here the result.json file from the folder that is created.",
  ],
  untouched:
    "<strong>Nothing has been saved.</strong> Your file is still where it was, unchanged, and the application keeps no copy.",
};

/** Líneas del archivo que ocupa un registro: una sola o un intervalo. */
const fileSpan = ([first, last]: readonly [number, number]) =>
  first === last ? `line ${first}` : `lines ${first}–${last}`;

export const review: Messages["review"] = {
  eyebrow: "Only you · reviewing the file in memory",
  title: "Review before fixing the range",
  sources: {
    android: "WhatsApp (Android format)",
    ios: "WhatsApp (iPhone format)",
    telegram: "Telegram Desktop",
  },
  summary: (total, source) =>
    `${plural(total, {
      one: `${total} record`,
      other: `${total} records`,
    })} · origin: ${source}. Events and attachments are barriers. They cannot be skipped.`,
  dateQuestion: {
    title: "How are the dates in this file written?",
    body: (first, second) =>
      `The date “${first}/${second}” appears in the file and nothing in it tells which number is the day. We do not guess: you choose.`,
    option: (day, month) => `Day ${day} of month ${month}`,
    pending: "Until you choose, no range can be reviewed.",
  },
  dateOrder: {
    day_month: "Dates are read as day/month/year: the file itself proves it.",
    month_day: "Dates are read as month/day/year: the file itself proves it.",
    year_first: "Dates are read as year, month and day.",
  },
  search: "Search in this file",
  searchSubmit: "Search",
  record: (record, fileLines, barrier) =>
    `Record ${record}${fileLines ? ` · ${fileSpan(fileLines)}` : ""}${barrier ? " · Barrier" : ""}`,
  truncated:
    "View limited by length. This record is a barrier; the file has not been trimmed.",
  invisible: "Show invisible characters as codes",
  invisibleCode: (code) => `[${code}]`,
  markBarrier: "Mark as event or attachment",
  previous: "Previous",
  next: "Next",
  first: "First record",
  last: "Last record (included)",
  prepare: "Review continuous range",
  cancel: "Cancel import",
};

export const range: Messages["range"] = {
  title: "Confirm the interpretation",
  note: "Names, phone numbers or other details written inside the messages will remain visible if you share them. If the split between author and body is wrong, cancel or choose another range.",
  checks: {
    boundaries: "I have checked where each message begins and ends.",
    participants:
      "I have checked participants and aliases. No labels are indistinguishable.",
    warnings:
      "I have reviewed the warnings and understand the limits of the file.",
  },
  change: "Change range",
  accept: "Accept interpretation and discard the file",
};

export const draft: Messages["draft"] = {
  eyebrow: "Only you · unsaved draft",
  title: "Choose what you are going to share",
  label: "Private label for the recipient",
  placeholder: "For example, Newsroom A",
  labelNote:
    "Use a short label with no real names. It never travels in the file.",
  share: (position) => `Share message ${position}`,
  count: (chosen, total) =>
    `You are going to share ${chosen} of ${plural(total, {
      one: `${total} message`,
      other: `${total} messages`,
    })}.`,
  discard: "Discard draft",
  preview: "View as recipient",
};
