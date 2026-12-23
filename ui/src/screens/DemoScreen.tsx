import { useRef, type RefObject } from "react";
import { ExposureReport } from "../components/ExposureReport";
import { Lines } from "../components/Lines";
import { useMessages } from "../i18n/I18nProvider";
import { Rich } from "../i18n/Rich";
import type { DemoStage, ScreenOf } from "../ipc/types";
import { DEMO_AUTHORIZED, DEMO_PROPOSED } from "../lib/rules";
import type { Send } from "../state/useController";

/** Paso en el que la fuente ficticia decide si amplía el contexto. */
const DECISION: DemoStage = 1;

function DemoFiles({ files }: { files: readonly string[] }) {
  const t = useMessages().demo;
  return (
    <section aria-label={t.filesLabel}>
      <p>{t.filesNote}</p>
      {files.map((file, index) => (
        <label key={index}>
          {t.file(index + 1)}
          <textarea readOnly value={file} />
        </label>
      ))}
    </section>
  );
}

function DemoActions({
  stage,
  send,
  reading,
}: {
  stage: DemoStage;
  send: Send;
  reading: RefObject<HTMLElement | null>;
}) {
  const t = useMessages().demo;
  const step = (approve: boolean) => send({ type: "demo_step", approve });
  const check = (different_receipt: boolean) =>
    send({ type: "demo_check", different_receipt });
  return (
    <div className="actions">
      {stage === 0 && (
        <button className="primary" onClick={() => step(true)}>
          {t.request}
        </button>
      )}
      {stage === DECISION && (
        <>
          <button onClick={() => step(false)}>{t.deny}</button>
          <button className="primary" onClick={() => step(true)}>
            {t.approve}
          </button>
        </>
      )}
      {stage === 2 && (
        <>
          <button onClick={() => check(false)}>{t.tampered}</button>
          <button onClick={() => check(true)}>{t.otherReceipt}</button>
          <button onClick={() => reading.current?.focus()}>
            {t.backToReading}
          </button>
          <button onClick={() => send({ type: "demo" })}>{t.restart}</button>
        </>
      )}
      <button onClick={() => send({ type: "home" })}>{t.leave}</button>
    </div>
  );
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
  const deciding = screen.stage === DECISION;
  return (
    <section className="narrow">
      <p className="eyebrow">{t.eyebrow}</p>
      <h1>{deciding ? t.title.decision : t.title.reading}</h1>
      <p>{t.stages[screen.stage]}</p>
      <section
        id="demo-reading"
        ref={reading}
        tabIndex={-1}
        aria-label={t.reading}
      >
        <Lines
          lines={screen.lines}
          source={deciding}
          authorizedPositions={deciding ? DEMO_AUTHORIZED : []}
          newPositions={screen.stage > 0 ? DEMO_PROPOSED : []}
        />
      </section>
      <ExposureReport report={screen.exposure} heading="h2" />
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
      <DemoActions stage={screen.stage} send={send} reading={reading} />
    </section>
  );
}
