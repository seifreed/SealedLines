import type { Messages } from "../../i18n/catalog";
import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView, OperationKind } from "../../ipc/types";
import type { Send } from "../../state/useController";

function describe(
  t: Messages["caseFile"]["operations"],
  operation: string,
  kind: OperationKind | undefined,
  written: boolean,
): string {
  const outcome = written ? "written" : "pending";
  return kind === "initial" ? t.initial[outcome] : t.other[outcome](operation);
}

/** Archivos que este dispositivo ha escrito o tiene pendientes de repetir. */
export function OperationList({
  operations,
  kinds,
  send,
}: {
  operations: CaseView["operations"];
  /** Qué es cada salida, por su nombre: lo dice el núcleo. */
  kinds: CaseView["operation_kinds"];
  send: Send;
}) {
  const t = useMessages().caseFile.operations;
  return (
    <section>
      <h2 className="title-sub">{t.title}</h2>
      {operations.length === 0 && <p>{t.empty}</p>}
      {operations.map(([operation, written]) => (
        <div className="operation" key={operation}>
          <span>{describe(t, operation, kinds[operation], written)}</span>
          <button onClick={() => send({ type: "retry", operation })}>
            {t.retry}
          </button>
        </div>
      ))}
    </section>
  );
}
