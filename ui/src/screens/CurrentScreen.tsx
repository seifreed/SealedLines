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
type Kept = ScreenOf<"case" | "preview" | "codes" | "scan" | "demo">;
const isKept = (screen: Screen): screen is Kept =>
  screen.type === "case" ||
  screen.type === "preview" ||
  screen.type === "codes" ||
  screen.type === "scan" ||
  screen.type === "demo";

/** Pantallas de un expediente, de un intercambio y del ejemplo. */
function KeptScreen({ screen, shell }: { screen: Kept; shell: Shell }) {
  const { view, send, act, showError } = shell.controller;
  const form = shell.forms;
  const { ask } = shell.dialogs;
  const { mode } = view;
  switch (screen.type) {
    case "case":
      return (
        <CaseScreen
          {...{ screen, mode, send, ask, showError }}
          form={form.case}
        />
      );
    case "preview":
      return <PreviewScreen screen={screen} form={form.preview} send={send} />;
    case "codes":
      return <CodesScreen screen={screen} send={send} />;
    case "scan":
      return <ScanScreen screen={screen} mode={mode} act={act} />;
    case "demo":
      return <DemoScreen screen={screen} send={send} />;
  }
}

/** Pantallas de entrada y de preparación de una entrega. */
function EntryScreen({
  screen,
  shell,
}: {
  screen: Exclude<Screen, Kept>;
  shell: Shell;
}) {
  const { view, send } = shell.controller;
  const form = shell.forms;
  const onDuress = () => shell.dialogs.openPanel("duress");
  switch (screen.type) {
    case "home":
      return <HomeScreen send={send} />;
    case "unlock":
      return (
        <UnlockScreen
          {...{ screen, send }}
          limits={view.limits}
          form={form.unlock}
        />
      );
    case "cases":
      return <CasesScreen {...{ screen, send, onDuress }} mode={view.mode} />;
    case "import":
      return <ImportScreen screen={screen} form={form.import} send={send} />;
    case "range":
      return <RangeScreen screen={screen} form={form.range} send={send} />;
    case "draft":
      return (
        <DraftScreen
          {...{ screen, send }}
          limits={view.limits}
          form={form.draft}
        />
      );
  }
}

/**
 * La pantalla que pide el núcleo, con su proyección y su formulario. El reparto
 * en dos grupos mantiene cada `switch` exhaustivo y dentro del límite de
 * complejidad.
 */
export function CurrentScreen(shell: Shell) {
  const { screen } = shell.controller.view;
  return isKept(screen) ? (
    <KeptScreen screen={screen} shell={shell} />
  ) : (
    <EntryScreen screen={screen} shell={shell} />
  );
}
