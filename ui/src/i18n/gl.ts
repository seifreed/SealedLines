// Catálogo de textos en gallego. Tiene exactamente las claves de `es`.
import type { Catalog } from "./messages";
import { caseFile, preview } from "./gl/case";
import { core } from "./gl/core";
import { codes, scan } from "./gl/exchange";
import { draft, importHelp, range, review } from "./gl/import";
import { duress, panic } from "./gl/protection";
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
} from "./gl/shell";
import { cases, demo, home, unlock } from "./gl/start";

export const gl: Catalog = {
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
