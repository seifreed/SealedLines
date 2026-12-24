import { useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import type { Action, Mode, WipeScope } from "../ipc/types";
import { Modal } from "./Modal";

/** Borrado de pánico: exige marcar que se entiende antes de destruir nada. */
export function PanicDialog({
  mode,
  onAction,
  onCancel,
}: {
  mode: Mode | null;
  onAction: (action: Action) => void;
  onCancel: () => void;
}) {
  const t = useMessages().panic;
  const [understood, setUnderstood] = useState(false);
  const wipe = (scope: WipeScope) =>
    onAction({ type: "panic", scope, confirmed: understood });
  return (
    <Modal title={t.title} onCancel={onCancel}>
      <p>{t.scope}</p>
      <p className="warning">{t.warning}</p>
      <p>{t.aftermath}</p>
      <label className="check warning">
        <input
          type="checkbox"
          checked={understood}
          onChange={(e) => setUnderstood(e.target.checked)}
        />
        {t.understood}
      </label>
      <div className="actions">
        <button onClick={onCancel}>{t.cancel}</button>
        {mode && (
          <button
            className="danger"
            disabled={!understood}
            onClick={() => wipe("current")}
          >
            {t.current[mode]}
          </button>
        )}
        <button
          className="danger"
          disabled={!understood}
          onClick={() => wipe("all")}
        >
          {t.all}
        </button>
      </div>
    </Modal>
  );
}
