import { useEffect, useRef, useState } from "react";
import { useMessages } from "../../i18n/I18nProvider";
import type { ShowError } from "../../state/useController";

/** Qué acredita la firma y el identificador completo para cotejarlo. */
export function VerificationDetails({
  receiptId,
  showError,
}: {
  receiptId: string;
  showError: ShowError;
}) {
  const t = useMessages().caseFile.checked;
  // Copiar no cambia nada a la vista: sin decirlo, quien no ve la pantalla
  // no sabe si ha funcionado. El fallo lo anuncia la alerta de la carcasa.
  const [copied, setCopied] = useState(false);
  // El portapapeles responde cuando quiere: si para entonces este expediente
  // ya no está a la vista (otra pantalla, el bloqueo), su resultado no se
  // anuncia sobre lo que haya en su lugar.
  const shown = useRef(false);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  const settle = (failed: boolean) => {
    if (!shown.current) return;
    setCopied(!failed);
    showError(failed ? "copy" : null);
  };
  const copy = () =>
    void navigator.clipboard.writeText(receiptId).then(
      () => {
        settle(false);
      },
      () => {
        settle(true);
      },
    );
  return (
    <details>
      <summary>{t.summary}</summary>
      <p>{t.scope}</p>
      <label>
        {t.identifier}
        <textarea readOnly value={receiptId} />
      </label>
      <p>{t.channel}</p>
      <button onClick={copy}>{t.copy}</button>
      <p role="status" aria-live="polite">
        {copied && t.copied}
      </p>
    </details>
  );
}
