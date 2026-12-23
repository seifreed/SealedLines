import { useMessages } from "../../i18n/I18nProvider";
import type { CaseView, Line } from "../../ipc/types";
import { pos } from "../../lib/format";
import {
  canCancelRequest,
  canReactivateRequest,
  exchangesPaused,
  previousRequest,
} from "../../lib/rules";
import type { Confirmation } from "../../state/useConfirm";

type Ask = (confirmation: Confirmation) => void;

function PreviousOption({
  line,
  caseView,
  ask,
}: {
  line: Line;
  caseView: CaseView;
  ask: Ask;
}) {
  const t = useMessages().caseFile.previous;
  const position = line.position - 1;
  const status = previousRequest(caseView.lines, line.position);
  const blocked = status !== "eligible" || exchangesPaused(caseView.comparison);
  return (
    <div>
      <span>{t.context(pos(line.position))}</span>
      <button
        disabled={blocked}
        onClick={() =>
          ask({
            title: t.title(pos(line.position)),
            body: t.body,
            action: { type: "request", position },
            codes: { type: "request", position, codes: true },
          })
        }
      >
        {t.ask}
      </button>
      {status !== "eligible" && <small>{t[status]}</small>}
    </div>
  );
}

/** Lo que se puede pedir a la fuente: cada hueco y el anterior a cada visible. */
export function RequestOptions({
  caseView,
  ask,
}: {
  caseView: CaseView;
  ask: Ask;
}) {
  const t = useMessages().caseFile.request;
  const paused = exchangesPaused(caseView.comparison);
  const hidden = caseView.lines.filter((line) => line.kind === "private");
  const visible = caseView.lines.filter((line) => line.kind === "revealed");
  return (
    <div className="requests">
      {hidden.map(({ position }) => (
        <div key={position}>
          <span>{t.message(pos(position))}</span>
          <button
            disabled={paused}
            onClick={() =>
              ask({
                title: t.title(pos(position)),
                body: t.body,
                action: { type: "request", position },
                codes: { type: "request", position, codes: true },
              })
            }
          >
            {t.ask}
          </button>
        </div>
      ))}
      {visible.map((line) => (
        <PreviousOption
          key={line.position}
          line={line}
          caseView={caseView}
          ask={ask}
        />
      ))}
    </div>
  );
}

/** Peticiones ya creadas en este dispositivo y su estado. */
export function RequestList({
  requests,
  ask,
}: {
  requests: CaseView["requests"];
  ask: Ask;
}) {
  const t = useMessages().caseFile.requests;
  if (requests.length === 0) return null;
  return (
    <section>
      <h3>{t.title}</h3>
      {requests.map(([position, state]) => (
        <div className="operation" key={position}>
          <span>{t.row(pos(position), state)}</span>
          {canCancelRequest(state) && (
            <button
              onClick={() =>
                ask({
                  title: t.cancel,
                  body: t.cancelBody,
                  action: { type: "cancel_request", position },
                })
              }
            >
              {t.cancel}
            </button>
          )}
          {canReactivateRequest(state) && (
            <button
              onClick={() =>
                ask({
                  title: t.reactivate,
                  body: t.reactivateBody,
                  action: { type: "reactivate_request", position },
                })
              }
            >
              {t.reactivate}
            </button>
          )}
        </div>
      ))}
    </section>
  );
}
