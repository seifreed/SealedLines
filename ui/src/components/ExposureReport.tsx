import type { Exposure } from "../ipc/types";

/** Recuento de lo que queda compartido tras una salida. No mide anonimato. */
export function ExposureReport({ report }: { report: Exposure }) {
  return (
    <section aria-label="Informe de exposición">
      <h3>Información que quedará compartida</h3>
      <table>
        <tbody>
          <tr>
            <th scope="row">Mensajes del tramo</th>
            <td>{report.total}</td>
          </tr>
          <tr>
            <th scope="row">Mensajes compartidos o reservados</th>
            <td>{report.shared}</td>
          </tr>
          <tr>
            <th scope="row">Mensajes privados</th>
            <td>{report.private}</td>
          </tr>
          <tr>
            <th scope="row">Mensajes conservados en privado</th>
            <td>{report.private_percent} %</td>
          </tr>
          <tr>
            <th scope="row">Fechas de cabecera compartidas</th>
            <td>0</td>
          </tr>
          <tr>
            <th scope="row">Nombres originales de cabecera compartidos</th>
            <td>0</td>
          </tr>
        </tbody>
      </table>
      <p>
        Es un recuento de mensajes, no una medida de anonimato. Incluye lo
        autorizado antes y esta propuesta; no confirma recepción. Los nombres,
        fechas y otros datos escritos dentro del cuerpo se mantienen.
      </p>
    </section>
  );
}
