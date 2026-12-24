import type { ReactNode } from "react";
import type { Screen, ScreenOf } from "../ipc/types";
import type { Controller } from "../state/useController";
import type { Dialogs } from "../state/useDialogs";
import type { FormSet } from "../state/useForms";
import { CaseScreen } from "./case/CaseScreen";
import { CasesScreen } from "./CasesScreen";
import { CodesScreen } from "./codes/CodesScreen";
import { DemoScreen } from "./DemoScreen";
import { DraftScreen } from "./DraftScreen";
import { HomeScreen } from "./HomeScreen";
import { ImportScreen } from "./import/ImportScreen";
import { PreviewScreen } from "./PreviewScreen";
import { RangeScreen } from "./RangeScreen";
import { ScanScreen } from "./scan/ScanScreen";
import { UnlockScreen } from "./UnlockScreen";

/** Lo que las pantallas reciben de la carcasa. */
export interface Shell {
  controller: Controller;
  dialogs: Dialogs;
  forms: FormSet;
}

type ScreenType = Screen["type"];
/** Cada pantalla del núcleo, con su proyección, y cómo se pinta. */
type Routes = {
  [K in ScreenType]: (screen: ScreenOf<K>, shell: Shell) => ReactNode;
};

/**
 * Una entrada por pantalla: si el núcleo gana una pantalla, esto no compila
 * hasta que tenga la suya. Cada entrada reparte a su pantalla la proyección,
 * su formulario y lo que necesita de la carcasa.
 */
const ROUTES: Routes = {
  home: (_, { controller }) => <HomeScreen send={controller.send} />,
  unlock: (screen, { controller, forms }) => (
    <UnlockScreen
      screen={screen}
      limits={controller.view.limits}
      form={forms.unlock}
      send={controller.send}
    />
  ),
  cases: (screen, { controller, dialogs }) => (
    <CasesScreen
      screen={screen}
      mode={controller.view.mode}
      send={controller.send}
      onDuress={() => dialogs.openPanel("duress")}
    />
  ),
  import: (screen, { controller, forms }) => (
    <ImportScreen
      screen={screen}
      search={forms.search}
      span={forms.span}
      send={controller.send}
    />
  ),
  range: (screen, { controller, forms }) => (
    <RangeScreen screen={screen} form={forms.range} send={controller.send} />
  ),
  draft: (screen, { controller, forms }) => (
    <DraftScreen
      screen={screen}
      limits={controller.view.limits}
      recipient={forms.recipient}
      selection={forms.draft}
      send={controller.send}
    />
  ),
  case: (screen, { controller, dialogs, forms }) => (
    <CaseScreen
      screen={screen}
      mode={controller.view.mode}
      form={forms.case}
      send={controller.send}
      ask={dialogs.ask}
      showError={controller.showError}
    />
  ),
  preview: (screen, { controller, forms }) => (
    <PreviewScreen
      screen={screen}
      form={forms.preview}
      send={controller.send}
    />
  ),
  codes: (screen, { controller }) => (
    <CodesScreen screen={screen} send={controller.send} />
  ),
  scan: (screen, { controller }) => (
    <ScanScreen
      screen={screen}
      mode={controller.view.mode}
      act={controller.act}
      maxPixels={controller.view.limits.scan_max_pixels}
    />
  ),
  demo: (screen, { controller }) => (
    <DemoScreen screen={screen} send={controller.send} />
  ),
};

/** La entrada de `type`, aplicada a la proyección de esa misma pantalla. */
function route<K extends ScreenType>(
  type: K,
  screen: ScreenOf<K>,
  shell: Shell,
): ReactNode {
  return ROUTES[type](screen, shell);
}

/** La pantalla que pide el núcleo, con su proyección y su formulario. */
export function CurrentScreen(shell: Shell) {
  const { screen } = shell.controller.view;
  return route(screen.type, screen, shell);
}
