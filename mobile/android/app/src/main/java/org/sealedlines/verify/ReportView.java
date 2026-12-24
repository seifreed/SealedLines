package org.sealedlines.verify;

import android.content.res.Resources;
import android.text.Editable;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.TextWatcher;
import android.text.style.BackgroundColorSpan;
import android.text.style.ForegroundColorSpan;
import android.text.style.TypefaceSpan;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.TextView;
import java.util.List;
import java.util.function.Consumer;

/**
 * Pantalla del veredicto: pinta un {@link Report}, la referencia escrita para
 * cotejar y el resultado del cotejo. La referencia y su resultado vienen
 * siempre juntos del estado, así que lo que se lee al lado del campo es de lo
 * que hay escrito en él, también después de girar la pantalla.
 *
 * <p>Lo que enseña solo está en sus vistas mientras el veredicto está delante:
 * {@link #clear()} no deja en ellas ni el recibo ni la referencia escrita, y un
 * veredicto que no es una entrega comprobada tampoco conserva el recibo del
 * anterior.
 */
final class ReportView {
    /** Hueco del alias al componer el rótulo; ningún texto de la aplicación lo trae. */
    private static final String HOLE = "\u0000";

    private final View pane;
    private final LayoutInflater inflater;
    private final Resources resources;
    private Report shown;

    /** @param typed recibe la referencia cada vez que la persona la cambia */
    ReportView(View pane, LayoutInflater inflater, Consumer<String> typed) {
        this.pane = pane;
        this.inflater = inflater;
        this.resources = pane.getResources();
        this.<EditText>find(R.id.reference_input)
                .addTextChangedListener(
                        new TextWatcher() {
                            @Override
                            public void beforeTextChanged(
                                    CharSequence text, int start, int count, int after) {}

                            @Override
                            public void onTextChanged(
                                    CharSequence text, int start, int before, int count) {}

                            @Override
                            public void afterTextChanged(Editable text) {
                                typed.accept(text.toString());
                            }
                        });
    }

    /**
     * @param reference referencia escrita para cotejar
     * @param comparison resultado de cotejar esa referencia
     */
    void show(Report report, String reference, Comparison comparison) {
        if (report != shown) {
            shown = report;
            showVerdict(report);
        }
        showReference(reference);
        Labels.set(this.<TextView>find(R.id.compare_status), Texts.comparison(comparison));
    }

    /**
     * El veredicto deja de estar delante: las vistas, que solo se ocultan, no
     * se quedan con nada de él. Llamarlo otra vez no cambia nada.
     */
    void clear() {
        if (shown == null) {
            return;
        }
        shown = null;
        this.<TextView>find(R.id.verdict).setText("");
        this.<TextView>find(R.id.verdict_body).setText("");
        this.<TextView>find(R.id.verdict_code).setText("");
        pane.setAccessibilityPaneTitle(null);
        clearReceipt();
        showReference("");
        Labels.set(this.<TextView>find(R.id.compare_status), null);
    }

    /** Deja en el campo la referencia del estado, sin mover el cursor si ya está. */
    private void showReference(String reference) {
        EditText input = find(R.id.reference_input);
        if (!input.getText().toString().equals(reference)) {
            input.setText(reference);
            input.setSelection(input.length());
        }
    }

    private void showVerdict(Report report) {
        TextView verdict = find(R.id.verdict);
        TextView body = find(R.id.verdict_body);
        TextView code = find(R.id.verdict_code);
        boolean verified = report.status == Report.Status.VERIFIED;
        find(R.id.verified).setVisibility(verified ? View.VISIBLE : View.GONE);
        code.setVisibility(View.GONE);
        if (!verified) {
            clearReceipt();
        }
        switch (report.status) {
            case VERIFIED:
                verdict.setText(R.string.verified_title);
                body.setText(R.string.verified_body);
                showReceipt(report);
                break;
            case UNSUPPORTED:
                verdict.setText(R.string.unsupported_title);
                body.setText(Texts.unsupported(report.kind));
                break;
            default:
                verdict.setText(R.string.rejected_title);
                body.setText(Texts.rejection(report.code));
                code.setText(resources.getString(R.string.error_code, report.code));
                code.setVisibility(View.VISIBLE);
                break;
        }
        pane.setAccessibilityPaneTitle(verdict.getText());
        pane.scrollTo(0, 0);
    }

    /** Sin referencia del recibo, sin posiciones y sin su recuento. */
    private void clearReceipt() {
        this.<TextView>find(R.id.reference).setText("");
        this.<ViewGroup>find(R.id.lines).removeAllViews();
        this.<TextView>find(R.id.lines_summary).setText("");
    }

    private void showReceipt(Report report) {
        this.<TextView>find(R.id.reference).setText(report.receiptId);
        ViewGroup list = find(R.id.lines);
        list.removeAllViews();
        for (Report.Line line : report.lines) {
            list.addView(lineView(list, line));
        }
        int revealed = report.revealed();
        int hidden = report.hidden();
        this.<TextView>find(R.id.lines_summary)
                .setText(
                        resources.getString(
                                R.string.lines_summary,
                                resources.getQuantityString(
                                        R.plurals.lines_summary_revealed, revealed, revealed),
                                resources.getQuantityString(
                                        R.plurals.lines_summary_private, hidden, hidden)));
    }

    /**
     * Una posición: rótulo y, si está revelada, el texto que se firmó, con cada
     * carácter señalado por el núcleo escrito por su código.
     */
    private View lineView(ViewGroup list, Report.Line line) {
        View item = inflater.inflate(R.layout.item_line, list, false);
        TextView label = item.findViewById(R.id.line_label);
        TextView text = item.findViewById(R.id.line_text);
        if (line.revealed()) {
            // El rótulo se compone alrededor de un hueco, para saber dónde cae
            // el alias sin buscarlo en un texto que puede repetirlo.
            String frame = resources.getString(R.string.line_revealed, line.position, HOLE);
            int hole = frame.indexOf(HOLE);
            paint(
                    label,
                    shown(line.alias)
                            .within(
                                    frame.substring(0, hole),
                                    frame.substring(hole + HOLE.length())));
            paint(text, shown(line.text));
        } else {
            label.setText(resources.getString(R.string.line_private, line.position));
            text.setVisibility(View.GONE);
        }
        return item;
    }

    private Shown shown(List<Segment> segments) {
        return Shown.of(segments, code -> resources.getString(R.string.marked_character, code));
    }

    /**
     * Escribe el texto con sus códigos resaltados. Quien no lo ve oye cada
     * código nombrado como carácter invisible, no cinco letras sueltas.
     */
    private void paint(TextView view, Shown shown) {
        SpannableString painted = new SpannableString(shown.text);
        for (int i = 0; i < shown.marks(); i++) {
            int start = shown.start(i);
            int end = shown.end(i);
            painted.setSpan(
                    new BackgroundColorSpan(resources.getColor(R.color.mark, null)),
                    start,
                    end,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            painted.setSpan(
                    new ForegroundColorSpan(resources.getColor(R.color.on_mark, null)),
                    start,
                    end,
                    Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            painted.setSpan(
                    new TypefaceSpan("monospace"), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        view.setText(painted);
        view.setContentDescription(shown.marks() == 0 ? null : shown.spoken);
    }

    private <T extends View> T find(int id) {
        return pane.findViewById(id);
    }
}
