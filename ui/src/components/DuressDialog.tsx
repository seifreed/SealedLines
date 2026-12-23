import { useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import type { Action } from "../ipc/types";
import { PHRASE_MIN_CHARS } from "../lib/rules";
import { Modal } from "./Modal";

function PhraseField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label>
      {label}
      <input
        type="password"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        autoComplete="off"
        spellCheck={false}
        minLength={PHRASE_MIN_CHARS}
        required
      />
    </label>
  );
}

/** Frase de coacción del modo abierto. Las frases no salen de este diálogo. */
export function DuressDialog({
  onAction,
  onCancel,
}: {
  onAction: (action: Action) => void;
  onCancel: () => void;
}) {
  const t = useMessages().duress;
  const [current, setCurrent] = useState("");
  const [phrase, setPhrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  return (
    <Modal title={t.title} onCancel={onCancel}>
      <p>{t.purpose}</p>
      <p className="warning">{t.warning}</p>
      <p>{t.secrecy}</p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onAction({ type: "set_duress", current, phrase, confirmation });
        }}
      >
        <PhraseField label={t.current} value={current} onChange={setCurrent} />
        <PhraseField label={t.phrase} value={phrase} onChange={setPhrase} />
        <PhraseField
          label={t.confirmation}
          value={confirmation}
          onChange={setConfirmation}
        />
        <div className="actions">
          <button type="button" onClick={onCancel}>
            {t.cancel}
          </button>
          <button
            type="button"
            onClick={() => onAction({ type: "clear_duress" })}
          >
            {t.clear}
          </button>
          <button className="primary">{t.save}</button>
        </div>
      </form>
    </Modal>
  );
}
