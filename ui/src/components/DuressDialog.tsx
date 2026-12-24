import { useEffect, useRef, useState } from "react";
import { useMessages } from "../i18n/I18nProvider";
import type { Refusal } from "../ipc/text";
import type { Action, Limits } from "../ipc/types";
import { useCoreText } from "./coreText";
import { Modal } from "./Modal";
import { PhraseField } from "./PhraseField";

/** Las tres frases del formulario. */
interface Phrases {
  current: string;
  phrase: string;
  confirmation: string;
}

const EMPTY: Phrases = { current: "", phrase: "", confirmation: "" };

/**
 * Lo que queda escrito cuando el núcleo rechaza guardar. La frase del almacén
 * es el secreto que lo abre todo: se retira siempre y hay que volver a
 * escribirla, que además es lo único que demuestra quién reintenta. La frase
 * de coacción nueva todavía no abre ni destruye nada, así que se conserva
 * para no obligar a inventarla y repetirla otra vez; salvo que coincida con
 * la del almacén, porque conservarla sería conservar esa. La interfaz no lee
 * qué campo rechazó el núcleo (decisión 0026): la regla es la misma para
 * todos los rechazos y no decide nada sobre lo que el núcleo acepta.
 */
function afterRefusal(phrases: Phrases): Phrases {
  const repeated =
    phrases.phrase === phrases.current ||
    phrases.confirmation === phrases.current;
  return repeated ? EMPTY : { ...phrases, current: "" };
}

/**
 * En qué punto está el guardado: escribiendo, esperando al núcleo, con su
 * respuesta recién llegada y aún sin leer, o ya guardado.
 */
type Phase = "editing" | "waiting" | "answered" | "saved";

/** Por qué no se guardó: el motivo del núcleo, o que no llegó a responder. */
type Failure = { refusal: Refusal } | "unanswered";

/**
 * Frase de coacción del modo abierto. Las frases viven solo en este diálogo
 * y desaparecen con él: al guardar, al volver, y cuando la aplicación lo
 * cierra porque la vista se cubre, se bloquea o cambia de pantalla. Sigue
 * abierto hasta conocer el resultado, y un rechazo se lee aquí dentro.
 */
export function DuressDialog({
  limits,
  refusal,
  onSave,
  onClear,
  onClose,
}: {
  limits: Limits;
  /** El motivo del fallo que el núcleo proyecta ahora mismo, si hay alguno. */
  refusal: Refusal | null;
  /** Pide guardar; resuelve a `true` si el núcleo respondió. */
  onSave: (action: Action) => Promise<boolean>;
  /** La persona quiere quitar la frase: se le pedirá confirmación. */
  onClear: () => void;
  onClose: () => void;
}) {
  const { duress: t, errors } = useMessages();
  const core = useCoreText();
  const [phrases, setPhrases] = useState(EMPTY);
  const [phase, setPhase] = useState<Phase>("editing");
  const [failure, setFailure] = useState<Failure | null>(null);
  /** Intentos fallidos: cada uno devuelve el foco a la frase del almacén. */
  const [failed, setFailed] = useState(0);
  const currentField = useRef<HTMLInputElement>(null);
  const minLength = limits.phrase_min_chars;

  // La respuesta se lee durante el propio render, cuando la proyección que
  // trae ya es la vigente: sin motivo de fallo, el núcleo ha guardado.
  if (phase === "answered") {
    if (refusal === null) {
      setPhrases(EMPTY);
      setPhase("saved");
    } else {
      setPhrases(afterRefusal(phrases));
      setFailure({ refusal });
      setFailed(failed + 1);
      setPhase("editing");
    }
  }

  useEffect(() => {
    if (phase === "saved") onClose();
  }, [phase, onClose]);
  useEffect(() => {
    if (failed > 0) currentField.current?.focus();
  }, [failed]);

  const save = async () => {
    if (phase !== "editing") return;
    setPhase("waiting");
    const answered = await onSave({ type: "set_duress", ...phrases });
    if (answered) {
      setPhase("answered");
      return;
    }
    // Sin respuesta no se sabe qué pasó: no se conserva ninguna frase.
    setPhrases(EMPTY);
    setFailure("unanswered");
    setFailed((count) => count + 1);
    setPhase("editing");
  };
  const waiting = phase !== "editing";
  const field = (name: keyof Phrases) => ({
    label: t[name],
    minLength,
    value: phrases[name],
    onChange: (value: string) => {
      setPhrases((written) => ({ ...written, [name]: value }));
    },
  });
  return (
    <Modal title={t.title} onCancel={onClose}>
      <p>{t.purpose}</p>
      <p className="warning">{t.warning}</p>
      <p>{t.secrecy}</p>
      {failure && (
        <p role="alert" className="error">
          {failure === "unanswered"
            ? errors.rejected
            : core.refusal(failure.refusal)}
        </p>
      )}
      <form
        aria-busy={waiting}
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <PhraseField {...field("current")} inputRef={currentField} />
        <PhraseField {...field("phrase")} />
        <PhraseField {...field("confirmation")} />
        <div className="actions">
          <button type="button" onClick={onClose}>
            {t.cancel}
          </button>
          <button type="button" disabled={waiting} onClick={onClear}>
            {t.clear}
          </button>
          <button className="primary" disabled={waiting}>
            {t.save}
          </button>
        </div>
      </form>
    </Modal>
  );
}
