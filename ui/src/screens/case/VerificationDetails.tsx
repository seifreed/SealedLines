import { useMessages } from "../../i18n/I18nProvider";

/** Qué acredita la firma y el identificador completo para cotejarlo. */
export function VerificationDetails({
  receiptId,
  showError,
}: {
  receiptId: string;
  showError: (message: string) => void;
}) {
  const messages = useMessages();
  const t = messages.caseFile.checked;
  const copy = () =>
    void navigator.clipboard.writeText(receiptId).catch(() => {
      showError(messages.errors.copy);
    });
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
    </details>
  );
}
