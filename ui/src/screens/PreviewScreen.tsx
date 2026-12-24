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

/**
 * La acción que confirma la revisión, según para qué se revisa. Si la
 * salida va a un archivo lleva el nombre que se propone para él: el de
 * `files` que corresponde a la clase de salida que dice el núcleo.
 */
export function outcome(
  preview: Preview,
  all: boolean,
  codes: boolean,
  files: Messages["files"],
): Action {
  const named = preview.output === null ? {} : { file: files[preview.output] };
  const extra = codes ? { codes: true } : named;
  if (preview.purpose === "delivery")
    return { type: "accept_delivery", preview_id: preview.id };
  if (preview.purpose === "grant")
    return {
      type: "decide",
      preview_id: preview.id,
      approve: true,
      confirm_all: all,
      ...extra,
    };
  return { type: "commit", preview_id: preview.id, confirm_all: all, ...extra };
}

function titleOf(
  format: Format,
  t: Messages["preview"],
  preview: Preview,
  positions: string,
) {
  if (preview.purpose === "grant")
    return format.plural(t.title.grant, preview.positions.length, {
      positions,
    });
  return preview.purpose === "delivery" ? t.title.delivery : t.title.outgoing;
}

function PreviewHeading({ preview }: { preview: Preview }) {
  const t = useMessages().preview;
  const format = useFormat();
  const positions = format.list(preview.positions.map(pos));
  const count = preview.positions.length;
  const delivery = preview.purpose === "delivery";
  return (
    <>
      <p className="eyebrow">
        {delivery ? t.eyebrow.delivery : t.eyebrow.outgoing}
      </p>
      <ScreenTitle look="section">
        {titleOf(format, t, preview, positions)}
      </ScreenTitle>
      <p>
        {preview.label ? (
          <Rich
            text={format.form(t.summary.labelled, count)}
            slots={{ label: <strong>{preview.label}</strong>, positions }}
          />
        ) : (
          format.plural(t.summary.plain, count, { positions })
        )}
      </p>
      {preview.purpose === "grant" && <p className="warning">{t.unproven}</p>}
      {preview.exposure && <ExposureReport report={preview.exposure} />}
      {preview.previously_denied && <p className="warning">{t.denied}</p>}
    </>
  );
}

function PreviewLines({ preview }: { preview: Preview }) {
  const t = useMessages().preview;
  return (
    <div className="columns">
      {preview.lines.length > 0 && (
        <section>
          <h2 className="title-sub">{t.output}</h2>
          <Lines lines={preview.lines} newPositions={preview.positions} />
        </section>
      )}
      {preview.cumulative.length > 0 && (
        <section>
          <h2 className="title-sub">{t.cumulative}</h2>
          <Lines
            lines={preview.cumulative}
            newPositions={preview.positions}
            source
            authorizedPositions={preview.authorized}
          />
        </section>
      )}
    </div>
  );
}

function PreviewActions({
  preview,
  all,
  send,
}: {
  preview: Preview;
  all: boolean;
  send: Send;
}) {
  const { preview: t, files } = useMessages();
  const delivery = preview.purpose === "delivery";
  const blocked = preview.all_visible && !all;
  return (
    <div className="actions">
      <button onClick={() => send({ type: "cancel_preview" })}>
        {t.cancel}
      </button>
      {preview.purpose === "grant" && (
        <button
          onClick={() =>
            send({
              type: "decide",
              preview_id: preview.id,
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
        onClick={() => send(outcome(preview, all, false, files))}
      >
        {delivery ? t.accept.delivery : t.accept.outgoing}
      </button>
      {!delivery && (
        <button
          disabled={blocked}
          onClick={() => send(outcome(preview, all, true, files))}
        >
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
  const { preview } = screen;
  const { all } = form.value;
  return (
    <>
      <PreviewHeading preview={preview} />
      <PreviewLines preview={preview} />
      {preview.purpose !== "delivery" && <p className="warning">{t.bodies}</p>}
      {preview.all_visible && (
        <label className="check warning">
          <input
            type="checkbox"
            checked={all}
            onChange={(e) => form.set({ all: e.target.checked })}
          />
          {t.confirmAll}
        </label>
      )}
      <PreviewActions preview={preview} all={all} send={send} />
    </>
  );
}
