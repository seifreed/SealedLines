import { useId } from "react";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { CaseView, OperationView } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** Nombre de una salida: qué es y si consta como escrita. */
function OperationName({ operation }: { operation: OperationView }) {
  const t = useMessages().caseFile.operations;
  const format = useFormat();
  const outcome = operation.written ? "written" : "pending";
  return operation.kind === "initial"
    ? t.initial[outcome]
    : format.text(t.other[outcome], { operation: operation.name });
}

/** Archivos que este dispositivo ha escrito o tiene pendientes de repetir. */
export function OperationList({
  operations,
  send,
}: {
  /** Cada salida con lo que es y lo que admite: lo dice el núcleo. */
  operations: CaseView["operations"];
  send: Send;
}) {
  const t = useMessages().caseFile.operations;
  // Cada fila repite el mismo botón: su descripción dice de qué salida es.
  const id = useId();
  return (
    <section>
      <h2 className="title-sub">{t.title}</h2>
      {operations.length === 0 && <p>{t.empty}</p>}
      {operations.map((operation, row) => (
        <div className="operation" key={operation.name}>
          <span id={`${id}-${row}`}>
            <OperationName operation={operation} />
          </span>
          {operation.retryable && (
            <button
              aria-describedby={`${id}-${row}`}
              onClick={() => send({ type: "retry", operation: operation.name })}
            >
              {t.retry}
            </button>
          )}
        </div>
      ))}
    </section>
  );
}
