import type { Action, View } from "../ipc/types";
import type { Send } from "../state/useController";
import type { Dialogs } from "../state/useDialogs";
import { ConfirmDialog } from "./ConfirmDialog";
import { DuressDialog } from "./DuressDialog";
import { PanicDialog } from "./PanicDialog";

/** El diálogo abierto, si lo hay. Al aceptar se cierra antes de enviar. */
export function AppDialogs({
  dialogs,
  view,
  send,
}: {
  dialogs: Dialogs;
  view: View;
  send: Send;
}) {
  const { confirm, panel, cancelConfirm, closePanel } = dialogs;
  const codes = confirm?.codes;
  const confirmWith = (action: Action) => {
    cancelConfirm();
    send(action);
  };
  const fromPanel = (action: Action) => {
    closePanel();
    send(action);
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
          onCancel={closePanel}
          onAction={fromPanel}
        />
      )}
    </>
  );
}
