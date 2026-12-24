package org.sealedlines.verify;

import android.app.Activity;
import android.os.Handler;
import android.widget.TextView;

/**
 * Las tres pantallas de la actividad: inicio, lectura con la cámara y
 * veredicto. Pinta un {@link ViewState}; no decide nada ni guarda estado
 * propio, salvo la cámara, que {@link CameraGate} enciende solo con la lectura
 * delante. Pintar dos veces el mismo estado no cambia nada.
 *
 * <p>Las pantallas que no se ven solo están ocultas, así que al salir del
 * veredicto se vacía: el recibo y la referencia escrita no se quedan en vistas
 * que ya nadie mira.
 */
final class Screens {
    private final Activity activity;
    private final Handler core;
    private final Presenter presenter;
    private final ReportView report;
    private final CameraGate gate = new CameraGate();
    private Scanner scanner;

    Screens(Activity activity, Handler core, Presenter presenter) {
        this.activity = activity;
        this.core = core;
        this.presenter = presenter;
        this.report =
                new ReportView(
                        activity.findViewById(R.id.result),
                        activity.getLayoutInflater(),
                        presenter::reference);
    }

    /** @param foreground la actividad está delante y puede usar la cámara */
    void render(ViewState state, boolean foreground) {
        // La cámara se suelta antes de retirar su vista previa de la pantalla.
        if (gate.release(state, foreground)) {
            scanner.close();
            scanner = null;
        }
        Labels.show(activity.findViewById(R.id.home), state.screen == ViewState.Screen.HOME);
        Labels.show(activity.findViewById(R.id.scan), state.screen == ViewState.Screen.SCAN);
        Labels.show(activity.findViewById(R.id.result), state.screen == ViewState.Screen.RESULT);
        switch (state.screen) {
            case HOME:
                report.clear();
                Labels.set(activity.findViewById(R.id.home_status), Texts.home(state.notice));
                break;
            case SCAN:
                report.clear();
                renderScan(state.progress);
                break;
            default:
                report.show(state.report, state.reference, state.comparison);
                break;
        }
        if (gate.acquire(state, foreground)) {
            openCamera(state.ticket);
        }
    }

    private void renderScan(ScanEvent progress) {
        TextView status = activity.findViewById(R.id.scan_status);
        switch (progress.status) {
            case PARTIAL:
                Labels.set(
                        status,
                        activity.getString(
                                R.string.scan_progress, progress.received, progress.total));
                break;
            case NOTICE:
                Labels.set(status, Texts.notice(progress.code));
                break;
            default:
                Labels.set(status, R.string.scan_waiting);
                break;
        }
    }

    /** Una cámara por lectura: sus imágenes y sus fallos llevan su identificador. */
    private void openCamera(long ticket) {
        scanner =
                new Scanner(
                        activity,
                        activity.findViewById(R.id.preview),
                        core,
                        presenter.pixelLimit(),
                        new Scanner.Listener() {
                            @Override
                            public void onFrame(int width, int height, byte[] luma) {
                                presenter.frame(ticket, width, height, luma);
                            }

                            @Override
                            public void onUnavailable() {
                                presenter.cameraUnavailable(ticket);
                            }
                        });
        scanner.open();
    }
}
