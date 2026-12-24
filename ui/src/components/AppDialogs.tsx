import { useMessages } from "../i18n/I18nProvider";
import type { Action, View } from "../ipc/types";
import type { Act } from "../state/useController";
import type { Dialogs } from "../state/useDialogs";
import { ConfirmDialog } from "./ConfirmDialog";
import { DuressDialog } from "./DuressDialog";
import { PanicDialog } from "./PanicDialog";

/**
 * El diálogo abierto, si lo hay. Al aceptar se cierra antes de enviar, salvo
 * el de la frase de coacción al guardar: espera el resultado con sus frases y
 * se cierra él cuando el núcleo las acepta.
 */
export function AppDialogs({
  dialogs,
  view,
  act,
}: {
  dialogs: Dialogs;
  view: View;
  act: Act;
}) {
  const t = useMessages().duress;
  const { confirm, panel, ask, cancelConfirm, closePanel } = dialogs;
  const send = (action: Action) => void act(action);
  const codes = confirm?.codes;
  const confirmWith = (action: Action) => {
    cancelConfirm();
    send(action);
  };
  const fromPanel = (action: Action) => {
    closePanel();
    send(action);
  };
  // Quitarla es irreversible para quien dependía de ella: se confirma como
  // las demás acciones destructivas, y las frases escritas se van al pedirlo.
  const clearDuress = () => {
    closePanel();
    ask({
      title: t.clear,
      body: t.clearBody,
      action: { type: "clear_duress" },
    });
  };
  return (
    <>
      {confirm && (
        <ConfirmDialog
          title={confirm.title}
          onCancel={cancelConfirm}
          onConfirm={() => confirmWith(confirm.action)}
          onCodes={codes && (() => confirmWith(codes))}
        >
          <p>{confirm.body}</p>
        </ConfirmDialog>
      )}
      {panel === "panic" && (
        <PanicDialog
          mode={view.mode}
          onCancel={closePanel}
          onAction={fromPanel}
        />
      )}
      {panel === "duress" && !view.locked && (
        <DuressDialog
          limits={view.limits}
          refusal={view.error}
          onSave={act}
          onClear={clearDuress}
          onClose={closePanel}
        />
      )}
    </>
  );
}
