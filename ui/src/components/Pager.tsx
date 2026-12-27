import { useFormat, useMessages } from "../i18n/I18nProvider";

/** Paginación de una lista del núcleo. `page` empieza en cero. */
export function Pager({
  page,
  hasNext,
  previous,
  next,
  showNumber = false,
  onPage,
}: {
  page: number;
  /** Hay otra página detrás de esta: lo dice el núcleo. */
  hasNext: boolean;
  previous: string;
  next: string;
  showNumber?: boolean;
  onPage: (page: number) => void;
}) {
  const t = useMessages().pager;
  const format = useFormat();
  return (
    <div className="actions">
      <button disabled={page === 0} onClick={() => onPage(page - 1)}>
        {previous}
      </button>
      {showNumber && (
        <span>{format.text(t.page, { number: String(page + 1) })}</span>
      )}
      <button disabled={!hasNext} onClick={() => onPage(page + 1)}>
        {next}
      </button>
    </div>
  );
}
