// Catálogo de textos en catalán. Tiene exactamente las claves de `es`.
import type { Messages } from "./messages";
import { caseFile, preview } from "./ca/case";
import { core } from "./ca/core";
import { codes, scan } from "./ca/exchange";
import { draft, importHelp, range, review } from "./ca/import";
import { duress, panic } from "./ca/protection";
import {
  app,
  confirm,
  covered,
  crash,
  errors,
  exposure,
  footer,
  lines,
  pager,
} from "./ca/shell";
import { cases, demo, home, unlock } from "./ca/start";

export const ca: Messages = {
  app,
  footer,
  covered,
  crash,
  errors,
  confirm,
  pager,
  lines,
  exposure,
  panic,
  duress,
  home,
  unlock,
  cases,
  demo,
  importHelp,
  review,
  range,
  draft,
  caseFile,
  preview,
  codes,
  scan,
  core,
};
