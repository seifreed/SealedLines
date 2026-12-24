// Catálogo de textos en euskera. Tiene exactamente las claves de `es`.
import type { Catalog } from "./messages";
import { caseFile, preview } from "./eu/case";
import { core } from "./eu/core";
import { codes, scan } from "./eu/exchange";
import { draft, importHelp, range, review } from "./eu/import";
import { duress, panic } from "./eu/protection";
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
} from "./eu/shell";
import { cases, demo, home, unlock } from "./eu/start";

export const eu: Catalog = {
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
