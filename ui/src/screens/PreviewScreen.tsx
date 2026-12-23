import { ExposureReport } from "../components/ExposureReport";
import { Lines } from "../components/Lines";
import { ScreenTitle } from "../components/ScreenTitle";
import type { Messages } from "../i18n/catalog";
import type { Format } from "../i18n/format";
import { useFormat, useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { Action, Preview, ScreenOf } from "../ipc/types";
import { pos } from "../lib/format";
import type { Send } from "../state/useController";
import type { Form } from "../state/useForms";

/** La acción que confirma la revisión, según para qué se revisa. */
export function outcome(p: Preview, all: boolean, codes: boolean): Action {
  const extra = codes ? { codes: true } : {};
  if (p.purpose === "delivery")
    return { type: "accept_delivery", preview_id: p.id };
  if (p.purpose === "grant")
    return {
      type: "decide",
      preview_id: p.id,
      approve: true,
      confirm_all: all,
      ...extra,
    };
  return { type: "commit", preview_id: p.id, confirm_all: all, ...extra };
}

function titleOf(
  format: Format,
  t: Messages["preview"],
  p: Preview,
  positions: string,
) {
  if (p.purpose === "grant")
    return format.plural(t.title.grant, p.positions.length, { positions });
  return p.purpose === "delivery" ? t.title.delivery : t.title.outgoing;
}

function PreviewHeading({ preview: p }: { preview: Preview }) {
  const t = useMessages().preview;
  const format = useFormat();
  const positions = format.list(p.positions.map(pos));
  const count = p.positions.length;
  const delivery = p.purpose === "delivery";
  return (
    <>
      <p className="eyebrow">
        {delivery ? t.eyebrow.delivery : t.eyebrow.outgoing}
      </p>
      <ScreenTitle look="section">
        {titleOf(format, t, p, positions)}
      </ScreenTitle>
      <p>
        {p.label ? (
          <Rich
            text={format.form(t.summary.labelled, count)}
            slots={{ label: <strong>{p.label}</strong>, positions }}
          />
        ) : (
          format.plural(t.summary.plain, count, { positions })
        )}
      </p>
      {p.purpose === "grant" && <p className="warning">{t.unproven}</p>}
      {p.exposure && <ExposureReport report={p.exposure} />}
      {p.previously_denied && <p className="warning">{t.denied}</p>}
    </>
  );
}

function PreviewLines({ preview: p }: { preview: Preview }) {
  const t = useMessages().preview;
  return (
    <div className="columns">
      {p.lines.length > 0 && (
        <section>
          <h2 className="title-sub">{t.output}</h2>
          <Lines lines={p.lines} newPositions={p.positions} />
        </section>
      )}
      {p.cumulative.length > 0 && (
        <section>
          <h2 className="title-sub">{t.cumulative}</h2>
          <Lines
            lines={p.cumulative}
            newPositions={p.positions}
            source
            authorizedPositions={p.cumulative
              .filter((line) => line.kind === "revealed")
              .map((line) => line.position)}
          />
        </section>
      )}
    </div>
  );
}

function PreviewActions({
  preview: p,
  all,
  send,
}: {
  preview: Preview;
  all: boolean;
  send: Send;
}) {
  const t = useMessages().preview;
  const delivery = p.purpose === "delivery";
  const blocked = p.all_visible && !all;
  return (
    <div className="actions">
      <button onClick={() => send({ type: "discard" })}>{t.cancel}</button>
      {p.purpose === "grant" && (
        <button
          onClick={() =>
            send({
              type: "decide",
              preview_id: p.id,
              approve: false,
              confirm_all: false,
            })
          }
        >
          {t.deny}
        </button>
      )}
      <button
        className="primary"
        disabled={blocked}
        onClick={() => send(outcome(p, all, false))}
      >
        {delivery ? t.accept.delivery : t.accept.outgoing}
      </button>
      {!delivery && (
        <button disabled={blocked} onClick={() => send(outcome(p, all, true))}>
          {t.codes}
        </button>
      )}
    </div>
  );
}

/** Revisión de una salida o de una entrega recibida antes de confirmarla. */
export function PreviewScreen({
  screen,
  form,
  send,
}: {
  screen: ScreenOf<"preview">;
  form: Form<"preview">;
  send: Send;
}) {
  const t = useMessages().preview;
  const p = screen.preview;
  const { all } = form.value;
  return (
    <>
      <PreviewHeading preview={p} />
      <PreviewLines preview={p} />
      {p.purpose !== "delivery" && <p className="warning">{t.bodies}</p>}
      {p.all_visible && (
        <label className="check warning">
          <input
            type="checkbox"
            checked={all}
            onChange={(e) => form.set({ all: e.target.checked })}
          />
          {t.confirmAll}
        </label>
      )}
      <PreviewActions preview={p} all={all} send={send} />
    </>
  );
}
