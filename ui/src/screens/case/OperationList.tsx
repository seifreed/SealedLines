import { useId } from "react";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { CaseView, OperationKind } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** Nombre de una salida: qué es y si consta como escrita. */
function OperationName({
  operation,
  kind,
  written,
}: {
  operation: string;
  kind: OperationKind | undefined;
  written: boolean;
}) {
  const t = useMessages().caseFile.operations;
  const format = useFormat();
  const outcome = written ? "written" : "pending";
  return kind === "initial"
    ? t.initial[outcome]
    : format.text(t.other[outcome], { operation });
}

/** Archivos que este dispositivo ha escrito o tiene pendientes de repetir. */
export function OperationList({
  operations,
  kinds,
  retryable,
  send,
}: {
  operations: CaseView["operations"];
  /** Qué es cada salida, por su nombre: lo dice el núcleo. */
  kinds: CaseView["operation_kinds"];
  /** Salidas que el núcleo dejaría exportar otra vez ahora. */
  retryable: CaseView["retryable"];
  send: Send;
}) {
  const t = useMessages().caseFile.operations;
  // Cada fila repite el mismo botón: su descripción dice de qué salida es.
  const id = useId();
  return (
    <section>
      <h2 className="title-sub">{t.title}</h2>
      {operations.length === 0 && <p>{t.empty}</p>}
      {operations.map(([operation, written], row) => (
        <div className="operation" key={operation}>
          <span id={`${id}-${row}`}>
            <OperationName
              operation={operation}
              kind={kinds[operation]}
              written={written}
            />
          </span>
          {retryable.includes(operation) && (
            <button
              aria-describedby={`${id}-${row}`}
              onClick={() => send({ type: "retry", operation })}
            >
              {t.retry}
            </button>
          )}
        </div>
      ))}
    </section>
  );
}
