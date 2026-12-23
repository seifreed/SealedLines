import { useEffect, useMemo, useRef, useState } from "react";
import type { Action, CodeFrame, ExchangeKind } from "./ipc/types";

/** Tiempo que cada código permanece en pantalla durante el ciclo. */
export const FRAME_MS = 300;
/** Pausa entre dos imágenes enviadas al núcleo. */
const CAPTURE_MS = 120;
/** Lado mayor de la imagen reducida que recibe el núcleo. */
const CAPTURE_SIDE = 800;
/** Margen claro alrededor del código, en módulos. */
const QUIET = 4;

const KINDS: Record<ExchangeKind, string> = {
  initial: "Primera entrega",
  request: "Petición",
  grant: "Ampliación",
};

/** Trazado SVG de los módulos oscuros: un rectángulo por tramo horizontal. */
export function modulePath(size: number, modules: string): string {
  const packed = atob(modules);
  const dark = (i: number) =>
    (packed.charCodeAt(i >> 3) & (0x80 >> (i & 7))) !== 0;
  let path = "";
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      if (!dark(y * size + x)) continue;
      let end = x;
      while (end + 1 < size && dark(y * size + end + 1)) end++;
      const width = end - x + 1;
      path += `M${x + QUIET} ${y + QUIET}h${width}v1h-${width}z`;
      x = end;
    }
  return path;
}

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
      className="code"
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
  return (
    <section className="narrow">
      <p role="alert" className="error">
        No hay códigos que mostrar.
      </p>
      <div className="actions">
        <button className="primary" onClick={onDone}>
          Retirar los códigos
        </button>
      </div>
    </section>
  );
}

export function CodesScreen({
  kind,
  bytes,
  frames,
  onDone,
}: {
  kind: ExchangeKind;
  bytes: number;
  frames: CodeFrame[];
  onDone: () => void;
}) {
  const [step, setStep] = useState(0),
    [manual, setManual] = useState(reducedMotion);
  const total = frames.length;
  // Sin tramas no hay nada que dibujar: la posición se queda en la primera.
  const index = total > 0 ? step % total : 0;
  const frame = frames[index];
  useEffect(() => {
    if (manual || total < 2) return;
    const timer = setInterval(() => setStep((n) => (n + 1) % total), FRAME_MS);
    return () => clearInterval(timer);
  }, [manual, total]);
  if (!frame) return <NoCodes onDone={onDone} />;
  return (
    <section className="narrow">
      <p className="eyebrow">Intercambio sin archivos · {KINDS[kind]}</p>
      <h1>Muestra estos códigos a la otra cámara</h1>
      <p>
        En el otro equipo, elige «Leer con la cámara» y apunta a esta pantalla.
        {total > 1
          ? ` Son ${total} códigos que se repiten en bucle hasta que el otro equipo los tenga todos.`
          : " Es un único código."}{" "}
        Contienen los mismos {bytes} bytes que el archivo de intercambio.
      </p>
      <CodeImage frame={frame} label={`Código ${index + 1} de ${total}`} />
      <p aria-live={manual ? "polite" : "off"}>
        Código {index + 1} de {total}
      </p>
      {total > 1 && (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={manual}
              onChange={(e) => setManual(e.target.checked)}
            />
            Avance manual, sin animación
          </label>
          {manual && (
            <div className="actions">
              <button onClick={() => setStep((index + total - 1) % total)}>
                Código anterior
              </button>
              <button onClick={() => setStep((index + 1) % total)}>
                Código siguiente
              </button>
            </div>
          )}
        </>
      )}
      <p className="warning">
        Quien vea o grabe esta pantalla obtiene lo mismo que con el archivo: lo
        que has autorizado y nada más. Comprueba quién tiene delante. Mostrarlos
        no confirma que se hayan leído.
      </p>
      <div className="actions">
        <button className="primary" onClick={onDone}>
          Retirar los códigos
        </button>
      </div>
    </section>
  );
}

/** Luminancia reducida de una imagen RGBA, un byte por píxel, en base64. */
export function lumaBase64(rgba: Uint8ClampedArray): string {
  let binary = "";
  for (let start = 0; start < rgba.length; start += 4 * 8192) {
    const end = Math.min(rgba.length, start + 4 * 8192);
    const chunk = new Array<number>((end - start) / 4);
    for (let i = start, j = 0; i < end; i += 4, j++)
      chunk[j] =
        ((rgba[i] ?? 0) * 77 +
          (rgba[i + 1] ?? 0) * 150 +
          (rgba[i + 2] ?? 0) * 29) >>
        8;
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}

function cameraFailure(error: unknown): string {
  // Solo el nombre del fallo: su texto no se muestra ni se registra.
  const name =
    typeof error === "object" && error !== null && "name" in error
      ? String(error.name)
      : "";
  if (name === "NotAllowedError" || name === "SecurityError")
    return "No hay permiso para usar la cámara. Puedes concederlo en los ajustes del sistema o seguir con el intercambio por archivo.";
  if (name === "NotFoundError" || name === "OverconstrainedError")
    return "No se ha encontrado ninguna cámara en este equipo. Sigue con el intercambio por archivo.";
  if (name === "NotReadableError" || name === "AbortError")
    return "La cámara está ocupada o no responde. Cierra otras aplicaciones que la usen o sigue con el intercambio por archivo.";
  return "La cámara no está disponible en este equipo. Sigue con el intercambio por archivo.";
}

export function ScanScreen({
  received,
  total,
  fileLabel,
  act,
}: {
  received: number;
  total: number;
  fileLabel: string;
  act: (action: Action, background?: boolean) => Promise<boolean>;
}) {
  const video = useRef<HTMLVideoElement>(null);
  const [failure, setFailure] = useState<string | null>(null),
    [ready, setReady] = useState(false);
  useEffect(() => {
    let closed = false,
      stream: MediaStream | null = null,
      timer: ReturnType<typeof setTimeout> | undefined;
    const canvas = document.createElement("canvas");
    const release = () => {
      closed = true;
      clearTimeout(timer);
      stream?.getTracks().forEach((track) => track.stop());
      stream = null;
      if (video.current) video.current.srcObject = null;
      // Sin imágenes retenidas: el lienzo intermedio se vacía.
      canvas.width = canvas.height = 0;
    };
    const capture = async () => {
      const source = video.current;
      if (closed || !source) return;
      const width = source.videoWidth,
        height = source.videoHeight;
      if (source.readyState >= 2 && width > 0 && height > 0) {
        const scale = Math.min(1, CAPTURE_SIDE / Math.max(width, height));
        canvas.width = Math.max(1, Math.round(width * scale));
        canvas.height = Math.max(1, Math.round(height * scale));
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (context) {
          context.drawImage(source, 0, 0, canvas.width, canvas.height);
          const image = context.getImageData(0, 0, canvas.width, canvas.height);
          await act(
            {
              type: "scan_frame",
              width: image.width,
              height: image.height,
              luma: lumaBase64(image.data),
            },
            true,
          );
        }
      }
      if (!closed) timer = setTimeout(() => void capture(), CAPTURE_MS);
    };
    const open = async () => {
      if (typeof navigator.mediaDevices?.getUserMedia !== "function") {
        setFailure(cameraFailure(null));
        return;
      }
      try {
        const opened = await navigator.mediaDevices.getUserMedia({
          audio: false,
          video: {
            facingMode: "environment",
            width: { ideal: 1280 },
            height: { ideal: 720 },
          },
        });
        if (closed) {
          // La pantalla se cerró mientras el sistema pedía permiso.
          opened.getTracks().forEach((track) => track.stop());
          return;
        }
        stream = opened;
        if (video.current) {
          video.current.srcObject = opened;
          await video.current.play();
        }
        if (closed) return;
        setReady(true);
        void capture();
      } catch (error) {
        release();
        setFailure(cameraFailure(error));
      }
    };
    void open();
    return release;
  }, [act]);
  return (
    <section className="narrow">
      <p className="eyebrow">Intercambio sin archivos</p>
      <h1>Leer con la cámara</h1>
      {failure ? (
        <p role="alert" className="error">
          {failure}
        </p>
      ) : (
        <>
          <p>
            Apunta la cámara a los códigos del otro equipo hasta completar la
            lectura. Las imágenes se analizan en este dispositivo y no se
            guardan. La cámara se cierra al terminar, al cancelar y al bloquear.
          </p>
          <video
            ref={video}
            className="camera"
            muted
            playsInline
            aria-label="Vista de la cámara"
          />
          <p>
            {!ready
              ? "Abriendo la cámara…"
              : total === 0
                ? "Buscando el primer código…"
                : `Tramas recibidas: ${received} de ${total}`}
          </p>
          {total > 0 && (
            <progress
              aria-label="Tramas recibidas"
              max={total}
              value={received}
            />
          )}
        </>
      )}
      <div className="actions">
        <button onClick={() => void act({ type: "scan_cancel" })}>
          {failure ? "Volver" : "Cancelar la lectura"}
        </button>
        {failure && (
          <button
            className="primary"
            onClick={() => void act({ type: "choose_exchange" })}
          >
            {fileLabel}
          </button>
        )}
      </div>
    </section>
  );
}
