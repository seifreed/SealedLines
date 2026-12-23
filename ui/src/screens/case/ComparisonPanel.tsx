import { useMessages } from "../../i18n/I18nProvider";
import { Rich } from "../../i18n/Rich";
import type { Comparison } from "../../ipc/types";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Cotejo del identificador: su resultado, siempre visible, y cómo repetirlo. */
export function ComparisonPanel({
  comparison,
  paused,
  form,
  send,
}: {
  comparison: Comparison;
  /** El núcleo ha pausado los intercambios de este expediente. */
  paused: boolean;
  form: Form<"case">;
  send: Send;
}) {
  const t = useMessages().caseFile.comparison;
  const typed = form.value.comparison;
  return (
    <>
      <section aria-label={t.label}>
        <p role={paused ? "alert" : "status"} className="warning">
          {t.results[comparison]}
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
            slots={{ state: <strong>{t.states[comparison]}</strong> }}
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
