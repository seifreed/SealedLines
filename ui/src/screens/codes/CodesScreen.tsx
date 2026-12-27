import { useEffect, useMemo, useState } from "react";
import { ScreenTitle } from "../../components/ScreenTitle";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { CodeFrame, ScreenOf } from "../../ipc/types";
import { QUIET, modulePath } from "../../lib/qr";
import type { Send } from "../../state/useController";

/** Milisegundos que cada código queda en pantalla antes de pasar al siguiente. */
export const FRAME_MS = 300;

function reducedMotion(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

function CodeImage({ frame, label }: { frame: CodeFrame; label: string }) {
  const path = useMemo(
    () => modulePath(frame.size, frame.modules),
    [frame.size, frame.modules],
  );
  const side = frame.size + 2 * QUIET;
  return (
    <svg
      className="qr-code"
      role="img"
      aria-label={label}
      viewBox={`0 0 ${side} ${side}`}
      shapeRendering="crispEdges"
    >
      <rect width={side} height={side} fill="#ffffff" />
      <path d={path} fill="#000000" />
    </svg>
  );
}

/** El núcleo no ha enviado ninguna trama: solo queda retirar la pantalla. */
function NoCodes({ onDone }: { onDone: () => void }) {
  const t = useMessages().codes;
  return (
    <section className="narrow">
      <div role="alert">
        <ScreenTitle look="plain">{t.empty}</ScreenTitle>
      </div>
      <div className="actions">
        <button className="primary" onClick={onDone}>
          {t.done}
        </button>
      </div>
    </section>
  );
}

/** Avance a mano entre códigos, para quien no quiere animación. */
function ManualControls({
  manual,
  onManual,
  onStep,
}: {
  manual: boolean;
  onManual: (manual: boolean) => void;
  onStep: (delta: number) => void;
}) {
  const t = useMessages().codes;
  return (
    <>
      <label className="check">
        <input
          type="checkbox"
          checked={manual}
          onChange={(e) => onManual(e.target.checked)}
        />
        {t.manual}
      </label>
      {manual && (
        <div className="actions">
          <button onClick={() => onStep(-1)}>{t.previous}</button>
          <button onClick={() => onStep(1)}>{t.next}</button>
        </div>
      )}
    </>
  );
}

/** Muestra el documento de intercambio como códigos para la cámara del otro equipo. */
export function CodesScreen({
  screen,
  send,
}: {
  screen: ScreenOf<"codes">;
  send: Send;
}) {
  const t = useMessages().codes;
  const format = useFormat();
  const [step, setStep] = useState(0);
  const [manual, setManual] = useState(reducedMotion);
  const total = screen.frames.length;
  // Sin tramas no hay nada que dibujar: la posición se queda en la primera.
  const index = total > 0 ? step % total : 0;
  const frame = screen.frames[index];
  const done = () => send({ type: "codes_done" });
  useEffect(() => {
    if (manual || total < 2) return;
    const timer = setInterval(() => {
      setStep((current) => (current + 1) % total);
    }, FRAME_MS);
    return () => {
      clearInterval(timer);
    };
  }, [manual, total]);
  if (!frame) return <NoCodes onDone={done} />;
  const position = format.text(t.position, {
    current: format.integer(index + 1),
    total: format.integer(total),
  });
  return (
    <section className="narrow">
      <p className="eyebrow">
        {format.text(t.eyebrow, { kind: t.kinds[screen.kind] })}
      </p>
      <ScreenTitle>{t.title}</ScreenTitle>
      <p>
        {format.plural(t.instructions, total, {
          bytes: format.integer(screen.bytes),
        })}
      </p>
      <CodeImage frame={frame} label={position} />
      <p aria-live={manual ? "polite" : "off"}>{position}</p>
      {total > 1 && (
        <ManualControls
          manual={manual}
          onManual={setManual}
          onStep={(delta) => setStep((index + total + delta) % total)}
        />
      )}
      <p className="warning">{t.warning}</p>
      <div className="actions">
        <button className="primary" onClick={done}>
          {t.done}
        </button>
      </div>
    </section>
  );
}
