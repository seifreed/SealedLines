import { useMessages } from "../../i18n/I18nProvider";
import type { RangeBounds } from "../../ipc/types";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Primer y último registro del tramo continuo que se quiere revisar. */
export function RangeForm({
  bounds,
  enabled,
  form,
  send,
}: {
  /** Registros entre los que el núcleo admite un tramo. */
  bounds: RangeBounds;
  /** Sin orden de fecha decidido no se puede revisar ningún tramo. */
  enabled: boolean;
  form: Form<"import">;
  send: Send;
}) {
  const t = useMessages().review;
  // Hasta que la persona escribe, el tramo empieza donde dice el núcleo.
  const start = form.value.start ?? bounds.first;
  const end = form.value.end ?? bounds.first;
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
          min={bounds.first}
          max={bounds.last}
          value={start}
          onChange={(e) => form.set({ start: Number(e.target.value) })}
        />
      </label>
      <label>
        {t.last}
        <input
          type="number"
          min={bounds.first}
          max={bounds.last}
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
