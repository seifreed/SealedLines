import { useMessages } from "../../i18n/I18nProvider";
import type { DateOrder } from "../../ipc/types";
import type { Send } from "../../state/useController";

/** El archivo no permite saber qué número es el día: lo decide la persona. */
export function DateOrderQuestion({
  question: [first, second],
  order,
  send,
}: {
  question: [number, number];
  order: DateOrder | null;
  send: Send;
}) {
  const t = useMessages().review.dateQuestion;
  return (
    <section className="date-order" aria-labelledby="date-order-title">
      <h2 id="date-order-title">{t.title}</h2>
      <p>{t.body(first, second)}</p>
      <div className="actions">
        <button
          aria-pressed={order === "day_month"}
          onClick={() => send({ type: "set_date_order", day_first: true })}
        >
          {t.option(first, second)}
        </button>
        <button
          aria-pressed={order === "month_day"}
          onClick={() => send({ type: "set_date_order", day_first: false })}
        >
          {t.option(second, first)}
        </button>
      </div>
      {!order && <p className="warning">{t.pending}</p>}
    </section>
  );
}
