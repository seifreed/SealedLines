// Catálogo de textos en valenciano. Tiene exactamente las claves de `es`.
import type { Messages } from "./messages";
import { caseFile, preview } from "./ca-valencia/case";
import { core } from "./ca-valencia/core";
import { codes, scan } from "./ca-valencia/exchange";
import { draft, importHelp, range, review } from "./ca-valencia/import";
import { duress, panic } from "./ca-valencia/protection";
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
} from "./ca-valencia/shell";
import { cases, demo, home, unlock } from "./ca-valencia/start";

export const caValencia: Messages = {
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
