import { useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import type { Action, Limits } from "../ipc/types";
import { Modal } from "./Modal";

function PhraseField({
  label,
  minLength,
  value,
  onChange,
}: {
  label: string;
  minLength: number;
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
        minLength={minLength}
        required
      />
    </label>
  );
}

/** Frase de coacción del modo abierto. Las frases no salen de este diálogo. */
export function DuressDialog({
  limits,
  onAction,
  onCancel,
}: {
  limits: Limits;
  onAction: (action: Action) => void;
  onCancel: () => void;
}) {
  const t = useMessages().duress;
  const [current, setCurrent] = useState("");
  const [phrase, setPhrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const minLength = limits.phrase_min_chars;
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
        <PhraseField
          label={t.current}
          minLength={minLength}
          value={current}
          onChange={setCurrent}
        />
        <PhraseField
          label={t.phrase}
          minLength={minLength}
          value={phrase}
          onChange={setPhrase}
        />
        <PhraseField
          label={t.confirmation}
          minLength={minLength}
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
