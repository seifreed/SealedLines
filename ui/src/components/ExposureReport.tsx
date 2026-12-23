import { useMessages } from "../i18n/I18nProvider";
import type { Exposure } from "../ipc/types";

/** Recuento de lo que queda compartido tras una salida. No mide anonimato. */
export function ExposureReport({ report }: { report: Exposure }) {
  const t = useMessages().exposure;
  const rows: [string, string | number][] = [
    [t.total, report.total],
    [t.shared, report.shared],
    [t.private, report.private],
    [t.kept, t.percent(report.private_percent)],
    [t.dates, report.dates_shared],
    [t.names, report.names_shared],
  ];
  return (
    <section aria-label={t.label}>
      <h2 className="title-sub">{t.title}</h2>
      <table>
        <tbody>
          {rows.map(([name, value]) => (
            <tr key={name}>
              <th scope="row">{name}</th>
              <td>{value}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p>{t.note}</p>
    </section>
  );
}
