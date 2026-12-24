import { useMessages } from "../../i18n/I18nProvider";
import type { RangeBounds } from "../../ipc/types";
import type { Send } from "../../state/useController";
import type { Form } from "../../state/useForms";

/** Un extremo del tramo, acotado a los registros que el núcleo admite. */
function Bound({
  label,
  bounds,
  text,
  onChange,
}: {
  label: string;
  bounds: RangeBounds | null;
  /** Lo que el campo enseña: lo tecleado o, sin tocar, lo propuesto. */
  text: string;
  onChange: (text: string) => void;
}) {
  return (
    <label>
      {label}
      <input
        type="number"
        min={bounds?.first}
        max={bounds?.last}
        value={text}
        onChange={(e) => {
          onChange(e.target.value);
        }}
        required
      />
    </label>
  );
}

/** El registro que nombra `text`; nulo si está vacío o no es un número entero. */
function recordOf(text: string): number | null {
  const record = Number(text);
  return text.trim() !== "" && Number.isInteger(record) ? record : null;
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
  form: Form<"span">;
  send: Send;
}) {
  const t = useMessages().review;
  // Hasta que la persona escribe, el tramo es el primer registro que el
  // núcleo dice que puede entrar en uno; si ninguno puede, no hay tramo. Un
  // campo que la persona ha vaciado se queda vacío: no es «sin tocar».
  const proposed = bounds ? String(bounds.first) : "";
  const start = form.value.start ?? proposed;
  const end = form.value.end ?? proposed;
  return (
    <form
      className="range-form"
      onSubmit={(e) => {
        e.preventDefault();
        const first = recordOf(start);
        const last = recordOf(end);
        if (first !== null && last !== null)
          send({ type: "prepare_range", start: first, end: last });
      }}
    >
      <Bound
        label={t.first}
        bounds={bounds}
        text={start}
        onChange={(text) => form.set({ start: text })}
      />
      <Bound
        label={t.last}
        bounds={bounds}
        text={end}
        onChange={(text) => form.set({ end: text })}
      />
      <button className="primary" disabled={!enabled || !bounds}>
        {t.prepare}
      </button>
    </form>
  );
}
