import { useState } from "react";
import { Modal } from "./components/Modal";
import type { Action, Mode } from "./ipc/types";

export function PanicDialog({
  mode,
  onAction,
  onCancel,
}: {
  mode: Mode | null;
  onAction: (action: Action) => void;
  onCancel: () => void;
}) {
  const [understood, setUnderstood] = useState(false);
  const wipe = (scope: "current" | "all") =>
    onAction({ type: "panic", scope, confirmed: understood });
  return (
    <Modal title="Borrado de pánico" onCancel={onCancel}>
      <p>
        Vas a destruir los almacenes cifrados de este dispositivo: expedientes,
        claves de firma, peticiones y salidas pendientes. No hace falta la
        frase.
      </p>
      <p className="warning">
        No se puede deshacer y no hay copia. Perderás la posibilidad de ampliar
        las entregas que ya hiciste. Los archivos que ya tienen otras personas
        no se borran.
      </p>
      <p>
        Al terminar, la aplicación vuelve a la pantalla inicial sin ningún
        mensaje, como recién instalada. Es un borrado razonable, no forense:
        pueden quedar copias de seguridad, instantáneas del sistema o restos en
        el disco.
      </p>
      <label className="check warning">
        <input
          type="checkbox"
          checked={understood}
          onChange={(e) => setUnderstood(e.target.checked)}
        />
        Entiendo que se borrará para siempre.
      </label>
      <div className="actions">
        <button onClick={onCancel}>Volver sin borrar</button>
        {mode && (
          <button
            className="danger"
            disabled={!understood}
            onClick={() => wipe("current")}
          >
            {mode === "source"
              ? "Borrar solo «Preparar una entrega»"
              : "Borrar solo «Comprobar una entrega»"}
          </button>
        )}
        <button
          className="danger"
          disabled={!understood}
          onClick={() => wipe("all")}
        >
          Borrar los dos almacenes
        </button>
      </div>
    </Modal>
  );
}

export function DuressDialog({
  onAction,
  onCancel,
}: {
  onAction: (action: Action) => void;
  onCancel: () => void;
}) {
  const [current, setCurrent] = useState("");
  const [phrase, setPhrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const field = (
    label: string,
    value: string,
    change: (value: string) => void,
  ) => (
    <label>
      {label}
      <input
        type="password"
        value={value}
        onChange={(e) => change(e.target.value)}
        autoComplete="off"
        spellCheck={false}
        minLength={15}
        required
      />
    </label>
  );
  return (
    <Modal title="Frase de coacción" onCancel={onCancel}>
      <p>
        Es una segunda frase para cuando alguien te obligue a abrir la
        aplicación. Si la escribes al desbloquear este modo en lugar de la tuya,
        se destruyen los almacenes de los dos modos y se abre uno vacío, como en
        una instalación nueva.
      </p>
      <p className="warning">
        No hay aviso ni marcha atrás: quien la escriba, también tú por error, lo
        borra todo. No protege frente a quien ya copió el almacén o conoce tu
        frase real.
      </p>
      <p>
        La aplicación no indica si ya hay una guardada, para que tampoco lo sepa
        quien mire tu pantalla. Guardar otra sustituye la anterior. Vale solo
        para este modo.
      </p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onAction({ type: "set_duress", current, phrase, confirmation });
        }}
      >
        {field("Tu frase actual de este almacén", current, setCurrent)}
        {field("Frase de coacción (distinta de la tuya)", phrase, setPhrase)}
        {field("Repite la frase de coacción", confirmation, setConfirmation)}
        <div className="actions">
          <button type="button" onClick={onCancel}>
            Volver
          </button>
          <button
            type="button"
            onClick={() => onAction({ type: "clear_duress" })}
          >
            Quitar la frase de coacción
          </button>
          <button className="primary">Guardar frase de coacción</button>
        </div>
      </form>
    </Modal>
  );
}
