// Catálogo de textos en castellano: el idioma de referencia. Cualquier otro
// idioma registrado en `catalog.ts` debe tener exactamente estas claves.
import { caseFile, preview } from "./es/case";
import { core } from "./es/core";
import { codes, scan } from "./es/exchange";
import { draft, importHelp, range, review } from "./es/import";
import { duress, panic } from "./es/protection";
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
} from "./es/shell";
import { cases, demo, home, unlock } from "./es/start";

export const es = {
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
} as const;
