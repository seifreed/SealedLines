import { useFormat, useMessages } from "../../i18n/I18nProvider";
import { Rich } from "../../i18n/Rich";
import type { ImportReason, Limits } from "../../ipc/types";

function Steps({ steps }: { steps: readonly string[] }) {
  return (
    <ol>
      {steps.map((step) => (
        <li key={step}>{step}</li>
      ))}
    </ol>
  );
}

/** Qué ha pasado, con el límite del núcleo que se superó si fue por eso. */
function Explanation({
  reason,
  limits,
}: {
  reason: ImportReason;
  limits: Limits;
}) {
  const t = useMessages().importHelp.reasons;
  const format = useFormat();
  if (reason === "size")
    return format.text(t.size, {
      megabytes: format.megabytes(limits.import_max_bytes),
    });
  if (reason === "count")
    return format.text(t.count, {
      records: format.integer(limits.import_max_records),
    });
  return t[reason];
}

/** Qué archivo se esperaba y cómo obtenerlo, cuando no se pudo leer el elegido. */
export function ImportHelp({
  reason,
  limits,
}: {
  reason: ImportReason;
  /** Límites del núcleo: los textos citan los del importador. */
  limits: Limits;
}) {
  const t = useMessages().importHelp;
  return (
    <section className="import-help" aria-labelledby="import-help-title">
      <h2 id="import-help-title">{t.title}</h2>
      <p>
        <Explanation reason={reason} limits={limits} />
      </p>
      <h3>{t.expectedTitle}</h3>
      <p>{t.expected}</p>
      <h3>{t.whatsappTitle}</h3>
      <Steps steps={t.whatsapp} />
      <h3>{t.telegramTitle}</h3>
      <Steps steps={t.telegram} />
      <p>
        <Rich
          text={t.untouched}
          slots={{ strong: (text) => <strong>{text}</strong> }}
        />
      </p>
    </section>
  );
}
