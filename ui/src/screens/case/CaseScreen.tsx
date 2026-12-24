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
  const c = screen.case;
  const source = mode === "source";
  const side = source ? "source" : "viewer";
  const paused = !c.can_exchange;
  return (
    <>
      <div className="section-title">
        <div>
          <p className="eyebrow">{t.eyebrow[side]}</p>
          <ScreenTitle look="section">{c.label ?? t.untitled}</ScreenTitle>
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
        key={c.receipt_id}
        receiptId={c.receipt_id}
        showError={showError}
      />
      {c.comparison && (
        <ComparisonPanel
          comparison={c.comparison}
          paused={paused}
          form={form}
          send={send}
        />
      )}
      <div className={c.can_share_again ? "columns" : "reading"}>
        <section>
          <h2 className="title-sub">{t.reading[side]}</h2>
          <Lines
            lines={c.lines}
            newPositions={c.new_positions}
            authorizedPositions={c.authorized}
            source={source}
          />
          <RequestOptions caseView={c} ask={ask} />
        </section>
        {c.can_share_again && <AuthorizedPanel caseView={c} send={send} />}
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
