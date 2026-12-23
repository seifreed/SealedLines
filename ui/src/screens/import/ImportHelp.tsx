import { useMessages } from "../../i18n/I18nProvider";
import { Rich } from "../../i18n/Rich";
import type { ImportReadFailure } from "../../lib/rules";

function Steps({ steps }: { steps: readonly string[] }) {
  return (
    <ol>
      {steps.map((step) => (
        <li key={step}>{step}</li>
      ))}
    </ol>
  );
}

/** Qué archivo se esperaba y cómo obtenerlo, cuando no se pudo leer el elegido. */
export function ImportHelp({ code }: { code: ImportReadFailure }) {
  const t = useMessages().importHelp;
  return (
    <section className="import-help" aria-labelledby="import-help-title">
      <h2 id="import-help-title">{t.title}</h2>
      <p>{t.reasons[code]}</p>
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
