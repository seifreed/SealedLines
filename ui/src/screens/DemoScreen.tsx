import { useRef, type RefObject } from "react";
import { ExposureReport } from "../components/ExposureReport";
import { Lines } from "../components/Lines";
import { ScreenTitle } from "../components/ScreenTitle";
import { useFormat, useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { ScreenOf } from "../ipc/types";
import { pos } from "../lib/format";
import type { Send } from "../state/useController";
import { openDemo } from "./demoAction";

function DemoFiles({ files }: { files: readonly string[] }) {
  const t = useMessages().demo;
  const format = useFormat();
  return (
    <section aria-label={t.filesLabel}>
      <p>{t.filesNote}</p>
      {files.map((file, index) => (
        <label key={index}>
          {format.text(t.file, { number: String(index + 1) })}
          <textarea readOnly value={file} />
        </label>
      ))}
    </section>
  );
}

function DemoActions({
  screen,
  send,
  reading,
}: {
  screen: ScreenOf<"demo">;
  send: Send;
  reading: RefObject<HTMLElement | null>;
}) {
  const t = useMessages().demo;
  const format = useFormat();
  const { phase } = screen;
  const asked = { position: pos(screen.script.requested) };
  const step = (approve: boolean) => send({ type: "demo_step", approve });
  const check = (different_receipt: boolean) =>
    send({ type: "demo_check", different_receipt });
  return (
    <div className="actions">
      {phase === "delivered" && (
        <button className="primary" onClick={() => step(true)}>
          {format.text(t.request, asked)}
        </button>
      )}
      {phase === "requested" && (
        <>
          <button onClick={() => step(false)}>{t.deny}</button>
          <button className="primary" onClick={() => step(true)}>
            {format.text(t.approve, asked)}
          </button>
        </>
      )}
      {phase === "granted" && (
        <>
          <button onClick={() => check(false)}>{t.tampered}</button>
          <button onClick={() => check(true)}>{t.otherReceipt}</button>
          <button onClick={() => reading.current?.focus()}>
            {t.backToReading}
          </button>
          <button onClick={() => send(openDemo(t.conversation))}>
            {t.restart}
          </button>
        </>
      )}
      <button onClick={() => send({ type: "home" })}>{t.leave}</button>
    </div>
  );
}

/** Qué ha pasado en la etapa del ejemplo, con las posiciones de su guion. */
function StageSummary({ screen }: { screen: ScreenOf<"demo"> }) {
  const t = useMessages().demo.stages;
  const format = useFormat();
  const delivered = pos(screen.script.delivered);
  const requested = pos(screen.script.requested);
  const kept = screen.script.withheld;
  const withheld = format.list(kept.map(pos));
  if (screen.phase === "delivered")
    return format.text(t.delivered, { delivered });
  return screen.phase === "requested"
    ? format.plural(t.requested, kept.length, {
        delivered,
        requested,
        withheld,
      })
    : format.plural(t.granted, kept.length, { requested, withheld });
}

/** Ejemplo ficticio en memoria: petición, decisión de la fuente y comprobación. */
export function DemoScreen({
  screen,
  send,
}: {
  screen: ScreenOf<"demo">;
  send: Send;
}) {
  const t = useMessages().demo;
  const reading = useRef<HTMLElement>(null);
  const deciding = screen.phase === "requested";
  return (
    <section className="narrow">
      <p className="eyebrow">{t.eyebrow}</p>
      <ScreenTitle>{deciding ? t.title.decision : t.title.reading}</ScreenTitle>
      <p>
        <StageSummary screen={screen} />
      </p>
      <section ref={reading} tabIndex={-1} aria-label={t.reading}>
        <Lines
          lines={screen.lines}
          source={deciding}
          authorizedPositions={screen.authorized}
          newPositions={screen.proposed}
        />
      </section>
      <ExposureReport report={screen.exposure} />
      <p>
        <Rich
          text={t.receipt}
          slots={{ id: <code>{screen.receipt_id}</code> }}
        />
      </p>
      {!deciding && (
        <>
          <button onClick={() => send({ type: "demo_recipient" })}>
            {t.recipient}
          </button>
          {screen.files && <DemoFiles files={screen.files} />}
        </>
      )}
      <DemoActions screen={screen} send={send} reading={reading} />
    </section>
  );
}
