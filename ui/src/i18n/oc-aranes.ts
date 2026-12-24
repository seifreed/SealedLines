// Catálogo de textos en aranés. Tiene exactamente las claves de `es`.
import type { Catalog } from "./messages";
import { caseFile, preview } from "./oc-aranes/case";
import { core } from "./oc-aranes/core";
import { codes, scan } from "./oc-aranes/exchange";
import { draft, importHelp, range, review } from "./oc-aranes/import";
import { duress, panic } from "./oc-aranes/protection";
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
} from "./oc-aranes/shell";
import { cases, demo, home, unlock } from "./oc-aranes/start";

export const ocAranes: Catalog = {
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
