package org.sealedlines.verify;

import android.app.Activity;
import android.os.Handler;
import android.view.View;
import android.widget.TextView;

/**
 * Las tres pantallas de la actividad: inicio, lectura con la cámara y
 * veredicto. Pinta un {@link ViewState}; no decide nada ni guarda estado
 * propio, salvo la cámara, que está encendida solo con la lectura delante.
 */
final class Screens {
    private final Activity activity;
    private final Handler core;
    private final Presenter presenter;
    private final ReportView report;
    private Scanner scanner;
    private long scannerTicket;

    Screens(Activity activity, Handler core, Presenter presenter) {
        this.activity = activity;
        this.core = core;
        this.presenter = presenter;
        this.report =
                new ReportView(activity.findViewById(R.id.result), activity.getLayoutInflater());
    }

    /** Referencia que la persona ha escrito para cotejar. */
    String reference() {
        return report.reference();
    }

    /** @param foreground la actividad está delante y puede usar la cámara */
    void render(ViewState state, boolean foreground) {
        show(R.id.home, state.screen == ViewState.Screen.HOME);
        show(R.id.scan, state.screen == ViewState.Screen.SCAN);
        show(R.id.result, state.screen == ViewState.Screen.RESULT);
        switch (state.screen) {
            case HOME:
                renderHome(state.notice);
                break;
            case SCAN:
                renderScan(state.progress);
                break;
            default:
                report.show(state.report, state.comparison);
                break;
        }
        renderCamera(state, foreground);
    }

    private void show(int id, boolean visible) {
        activity.findViewById(id).setVisibility(visible ? View.VISIBLE : View.GONE);
    }

    private void renderHome(ViewState.Notice notice) {
        TextView status = activity.findViewById(R.id.home_status);
        int text = Texts.home(notice);
        if (text == 0) {
            status.setText(null);
        } else {
            status.setText(text);
        }
        status.setVisibility(text == 0 ? View.GONE : View.VISIBLE);
    }

    private void renderScan(ScanEvent progress) {
        TextView status = activity.findViewById(R.id.scan_status);
        switch (progress.status) {
            case PARTIAL:
                status.setText(
                        activity.getString(
                                R.string.scan_progress, progress.received, progress.total));
                break;
            case NOTICE:
                status.setText(Texts.notice(progress.code));
                break;
            default:
                status.setText(R.string.scan_waiting);
                break;
        }
    }

    /** Una cámara por lectura: se abre al entrar y se suelta al salir. */
    private void renderCamera(ViewState state, boolean foreground) {
        boolean reading = foreground && state.screen == ViewState.Screen.SCAN;
        if (scanner != null && !(reading && scannerTicket == state.ticket)) {
            scanner.close();
            scanner = null;
        }
        if (reading && scanner == null) {
            long ticket = state.ticket;
            scannerTicket = ticket;
            scanner =
                    new Scanner(
                            activity,
                            activity.findViewById(R.id.preview),
                            core,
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
}
