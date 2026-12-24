// Catálogo de textos en inglés. Tiene exactamente las claves de `es`.
import type { Catalog } from "./messages";
import { caseFile, preview } from "./en/case";
import { core } from "./en/core";
import { codes, scan } from "./en/exchange";
import { draft, importHelp, range, review } from "./en/import";
import { duress, panic } from "./en/protection";
import {
  app,
  confirm,
  covered,
  crash,
  dialogs,
  errors,
  exposure,
  files,
  footer,
  lines,
  pager,
} from "./en/shell";
import { cases, demo, home, unlock } from "./en/start";

export const en: Catalog = {
  app,
  footer,
  covered,
  crash,
  errors,
  confirm,
  pager,
  lines,
  exposure,
  dialogs,
  files,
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
