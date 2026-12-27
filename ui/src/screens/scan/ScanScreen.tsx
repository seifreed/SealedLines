import { ScreenTitle } from "../../components/ScreenTitle";
import { useEffect, type RefObject } from "react";
import type { Messages } from "../../i18n/catalog";
import type { Format } from "../../i18n/format";
import { useFormat, useMessages } from "../../i18n/I18nProvider";
import type { Mode, ScreenOf } from "../../ipc/types";
import type { Act } from "../../state/useController";
import { captureLuma, clearCanvas, type LumaFrame } from "./luma";
import { useCamera } from "./useCamera";

/** Milisegundos entre dos imágenes de la cámara enviadas al lector. */
const CAPTURE_MS = 120;

/**
 * Envía al núcleo, una tras otra y en segundo plano, las imágenes del vídeo.
 * Si una imagen no se puede leer, avisa con `onFailure` y no captura más: la
 * lectura no se queda parada en silencio.
 */
function useFrames(
  camera: {
    video: RefObject<HTMLVideoElement | null>;
    ready: boolean;
    onFailure: () => void;
  },
  act: Act,
  maxPixels: number,
) {
  const { video, ready, onFailure } = camera;
  useEffect(() => {
    if (!ready) return;
    let closed = false;
    // Se consulta tras cada espera: la pantalla puede haberse cerrado entretanto.
    const isClosed = () => closed;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const canvas = document.createElement("canvas");
    const capture = async () => {
      const source = video.current;
      if (isClosed() || !source) return;
      let frame: LumaFrame | null;
      try {
        frame = captureLuma(source, canvas, maxPixels);
      } catch {
        // El texto del fallo no se muestra ni se registra.
        onFailure();
        return;
      }
      if (frame) await act({ type: "scan_frame", ...frame }, "stream");
      if (!isClosed()) timer = setTimeout(() => void capture(), CAPTURE_MS);
    };
    void capture();
    return () => {
      closed = true;
      clearTimeout(timer);
      clearCanvas(canvas);
    };
  }, [video, ready, act, maxPixels, onFailure]);
}

function progressText(
  format: Format,
  t: Messages["scan"],
  ready: boolean,
  screen: ScreenOf<"scan">,
): string {
  if (!ready) return t.opening;
  return screen.total === 0
    ? t.searching
    : format.text(t.progress, {
        received: format.integer(screen.received),
        total: format.integer(screen.total),
      });
}

/** Lee con la cámara los códigos que muestra el otro equipo. */
export function ScanScreen({
  screen,
  mode,
  act,
  maxPixels,
}: {
  screen: ScreenOf<"scan">;
  mode: Mode | null;
  act: Act;
  /** Píxeles que el núcleo admite en una imagen. */
  maxPixels: number;
}) {
  const { scan: t, dialogs } = useMessages();
  const format = useFormat();
  const { video, failure, ready, fail } = useCamera();
  useFrames({ video, ready, onFailure: fail }, act, maxPixels);
  return (
    <section className="narrow">
      <p className="eyebrow">{t.eyebrow}</p>
      <ScreenTitle>{t.title}</ScreenTitle>
      {failure ? (
        <p role="alert" className="error">
          {t.failures[failure]}
        </p>
      ) : (
        <>
          <p>{t.instructions}</p>
          <video
            ref={video}
            className="camera"
            muted
            playsInline
            aria-label={t.camera}
          />
          {/* Un lector de pantalla anuncia cada trama recibida. */}
          <p role="status" aria-live="polite">
            {progressText(format, t, ready, screen)}
          </p>
          {screen.total > 0 && (
            <progress
              aria-label={t.progressLabel}
              max={screen.total}
              value={screen.received}
            />
          )}
        </>
      )}
      <div className="actions">
        <button onClick={() => void act({ type: "scan_cancel" })}>
          {failure ? t.back : t.cancel}
        </button>
        {failure && (
          <button
            className="primary"
            onClick={() =>
              void act({ type: "choose_exchange", filter: dialogs.exchange })
            }
          >
            {mode === "source" ? t.file.source : t.file.viewer}
          </button>
        )}
      </div>
    </section>
  );
}
