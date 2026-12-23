import { useMessages } from "../../i18n/I18nProvider";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Primer y último registro del tramo continuo que se quiere revisar. */
export function RangeForm({
  total,
  enabled,
  form,
  send,
}: {
  total: number;
  /** Sin orden de fecha decidido no se puede revisar ningún tramo. */
  enabled: boolean;
  form: Form<"import">;
  send: Send;
}) {
  const t = useMessages().review;
  const { start, end } = form.value;
  return (
    <form
      className="range-form"
      onSubmit={(e) => {
        e.preventDefault();
        send({ type: "prepare_range", start, end });
      }}
    >
      <label>
        {t.first}
        <input
          type="number"
          min="1"
          max={total}
          value={start}
          onChange={(e) => form.set({ start: Number(e.target.value) })}
        />
      </label>
      <label>
        {t.last}
        <input
          type="number"
          min={start}
          max={total}
          value={end}
          onChange={(e) => form.set({ end: Number(e.target.value) })}
        />
      </label>
      <button className="primary" disabled={!enabled}>
        {t.prepare}
      </button>
    </form>
  );
}
