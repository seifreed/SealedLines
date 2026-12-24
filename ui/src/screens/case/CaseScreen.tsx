import { Lines } from "../../components/Lines";
import { ScreenTitle } from "../../components/ScreenTitle";
import { useMessages } from "../../i18n/I18nProvider";
import type { Mode, ScreenOf } from "../../ipc/types";
import type { Confirmation } from "../../state/useConfirm";
import type { Send, ShowError } from "../../state/useController";
import type { Form } from "../../state/useForms";
import { AuthorizedPanel } from "./AuthorizedPanel";
import { ComparisonPanel } from "./ComparisonPanel";
import { OperationList } from "./OperationList";
import { RequestList, RequestOptions } from "./RequestList";
import { VerificationDetails } from "./VerificationDetails";

/**
 * Un expediente: lectura del tramo, cotejo, peticiones y salidas propias. El
 * modo solo elige rótulos y marcas; lo que se ofrece lo decide la proyección.
 */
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
  showError: ShowError;
}) {
  const { caseFile: t, dialogs } = useMessages();
  const caseView = screen.case;
  const source = mode === "source";
  const side = source ? "source" : "viewer";
  const paused = !caseView.can_exchange;
  return (
    <>
      <div className="section-title">
        <div>
          <p className="eyebrow">{t.eyebrow[side]}</p>
          <ScreenTitle look="section">
            {caseView.label ?? t.untitled}
          </ScreenTitle>
        </div>
        <div className="actions">
          <button
            disabled={paused}
            onClick={() =>
              send({ type: "choose_exchange", filter: dialogs.exchange })
            }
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
      {/* Con su expediente: ni «copiado» ni el desplegable pasan a otro. */}
      <VerificationDetails
        key={caseView.receipt_id}
        receiptId={caseView.receipt_id}
        showError={showError}
      />
      {caseView.comparison && (
        <ComparisonPanel
          comparison={caseView.comparison}
          paused={paused}
          form={form}
          send={send}
        />
      )}
      <div className={caseView.can_share_again ? "columns" : "reading"}>
        <section>
          <h2 className="title-sub">{t.reading[side]}</h2>
          <Lines
            lines={caseView.lines}
            newPositions={caseView.new_positions}
            authorizedPositions={caseView.authorized}
            source={source}
          />
          <RequestOptions caseView={caseView} ask={ask} />
        </section>
        {caseView.can_share_again && (
          <AuthorizedPanel caseView={caseView} send={send} />
        )}
      </div>
      <RequestList caseView={caseView} ask={ask} />
      <OperationList
        operations={caseView.operations}
        kinds={caseView.operation_kinds}
        retryable={caseView.retryable}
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
