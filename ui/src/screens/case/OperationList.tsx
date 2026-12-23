import type { Messages } from "../../i18n/catalog";
import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView } from "../../ipc/types";
import { isInitialOperation } from "../../lib/rules";
import type { Send } from "../../state/useController";

function describe(
  t: Messages["caseFile"]["operations"],
  operation: string,
  written: boolean,
): string {
  const outcome = written ? "written" : "pending";
  return isInitialOperation(operation)
    ? t.initial[outcome]
    : t.other[outcome](operation);
}

/** Archivos que este dispositivo ha escrito o tiene pendientes de repetir. */
export function OperationList({
  operations,
  send,
}: {
  operations: CaseView["operations"];
  send: Send;
}) {
  const t = useMessages().caseFile.operations;
  return (
    <section>
      <h3>{t.title}</h3>
      {operations.length === 0 && <p>{t.empty}</p>}
      {operations.map(([operation, written]) => (
        <div className="operation" key={operation}>
          <span>{describe(t, operation, written)}</span>
          <button onClick={() => send({ type: "retry", operation })}>
            {t.retry}
          </button>
        </div>
      ))}
    </section>
  );
}
