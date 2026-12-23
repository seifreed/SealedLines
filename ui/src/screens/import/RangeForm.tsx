import { useMessages } from "../../i18n/I18nProvider";
import type { RangeBounds } from "../../ipc/types";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Un extremo del tramo, acotado a los registros que el núcleo admite. */
function Bound({
  label,
  bounds,
  value,
  onChange,
}: {
  label: string;
  bounds: RangeBounds | null;
  /** Nulo mientras no haya ningún registro que proponer. */
  value: number | null;
  onChange: (value: number) => void;
}) {
  return (
    <label>
      {label}
      <input
        type="number"
        min={bounds?.first}
        max={bounds?.last}
        value={value ?? ""}
        onChange={(e) => {
          onChange(Number(e.target.value));
        }}
      />
    </label>
  );
}

/** Primer y último registro del tramo continuo que se quiere revisar. */
export function RangeForm({
  bounds,
  enabled,
  form,
  send,
}: {
  /** Registros entre los que cabe un tramo; nulo si no cabe ninguno. */
  bounds: RangeBounds | null;
  /** Sin orden de fecha decidido no se puede revisar ningún tramo. */
  enabled: boolean;
  form: Form<"import">;
  send: Send;
}) {
  const t = useMessages().review;
  // Hasta que la persona escribe, el tramo es el primer registro que el
  // núcleo dice que puede entrar en uno; si ninguno puede, no hay tramo.
  const proposed = bounds ? bounds.first : null;
  const start = form.value.start ?? proposed;
  const end = form.value.end ?? proposed;
  return (
    <form
      className="range-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (start !== null && end !== null)
          send({ type: "prepare_range", start, end });
      }}
    >
      <Bound
        label={t.first}
        bounds={bounds}
        value={start}
        onChange={(value) => form.set({ start: value })}
      />
      <Bound
        label={t.last}
        bounds={bounds}
        value={end}
        onChange={(value) => form.set({ end: value })}
      />
      <button className="primary" disabled={!enabled || !bounds}>
        {t.prepare}
      </button>
    </form>
  );
}
