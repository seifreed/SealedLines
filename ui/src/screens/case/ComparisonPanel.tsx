import { useMessages } from "../../i18n/I18nProvider";
import { Rich } from "../../i18n/Rich";
import type { Comparison } from "../../ipc/types";
import { exchangesPaused } from "../../lib/rules";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Cotejo del identificador: su resultado, siempre visible, y cómo repetirlo. */
export function ComparisonPanel({
  comparison,
  form,
  send,
}: {
  comparison: Comparison | null;
  form: Form<"case">;
  send: Send;
}) {
  const t = useMessages().caseFile.comparison;
  const typed = form.value.comparison;
  // Sin cotejo registrado, el identificador sigue pendiente de cotejar.
  const result: Comparison = comparison ?? "pendiente";
  return (
    <>
      <section aria-label={t.label}>
        <p
          role={exchangesPaused(comparison) ? "alert" : "status"}
          className="warning"
        >
          {t.results[result]}
        </p>
        <p>{t.authorship}</p>
        <p>{t.channel}</p>
      </section>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          form.set({ comparison: "" });
          send({ type: "compare", id: typed });
        }}
      >
        <p>
          <Rich
            text={t.state}
            slots={{ state: <strong>{comparison}</strong> }}
          />
        </p>
        <label>
          {t.received}
          <input
            value={typed}
            onChange={(e) => form.set({ comparison: e.target.value })}
            autoComplete="off"
            spellCheck={false}
          />
        </label>
        <button disabled={!typed}>{t.submit}</button>
      </form>
    </>
  );
}
