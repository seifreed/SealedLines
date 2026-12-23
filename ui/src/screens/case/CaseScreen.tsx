import { Lines } from "../../components/Lines";
import { useMessages } from "../../i18n/I18nProvider";
import type { Mode, ScreenOf } from "../../ipc/types";
import type { Confirmation } from "../../state/useConfirm";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";
import { AuthorizedPanel } from "./AuthorizedPanel";
import { ComparisonPanel } from "./ComparisonPanel";
import { OperationList } from "./OperationList";
import { RequestList, RequestOptions } from "./RequestList";
import { VerificationDetails } from "./VerificationDetails";

/** Un expediente: lectura del tramo, cotejo, peticiones y salidas propias. */
export function CaseScreen({
  screen,
  mode,
  form,
  send,
  ask,
  showError,
}: {
  screen: ScreenOf<"case">;
  mode: Mode | null;
  form: Form<"case">;
  send: Send;
  ask: (confirmation: Confirmation) => void;
  showError: (message: string) => void;
}) {
  const t = useMessages().caseFile;
  const c = screen.case;
  const source = mode === "source";
  const side = source ? "source" : "viewer";
  const paused = !c.can_exchange;
  return (
    <>
      <div className="section-title">
        <div>
          <p className="eyebrow">{t.eyebrow[side]}</p>
          <h2>{c.label ?? t.untitled}</h2>
        </div>
        <div className="actions">
          <button
            disabled={paused}
            onClick={() => send({ type: "choose_exchange" })}
          >
            {t.open[side]}
          </button>
          <button
            disabled={paused}
            onClick={() => send({ type: "scan_start" })}
          >
            {t.scan}
          </button>
        </div>
      </div>
      <VerificationDetails receiptId={c.receipt_id} showError={showError} />
      {c.comparison && (
        <ComparisonPanel
          comparison={c.comparison}
          paused={paused}
          form={form}
          send={send}
        />
      )}
      <div className={source ? "columns" : "reading"}>
        <section>
          <h3>{t.reading[side]}</h3>
          <Lines
            lines={c.lines}
            newPositions={c.new_positions}
            authorizedPositions={c.authorized}
            source={source}
          />
          {!source && <RequestOptions caseView={c} ask={ask} />}
        </section>
        {source && <AuthorizedPanel caseView={c} send={send} />}
      </div>
      <RequestList caseView={c} ask={ask} />
      <OperationList
        operations={c.operations}
        kinds={c.operation_kinds}
        send={send}
      />
      <button
        className="danger"
        onClick={() =>
          ask({
            title: t.remove,
            body: t.removeBody,
            action: { type: "delete", confirmed: true },
          })
        }
      >
        {t.remove}
      </button>
    </>
  );
}
