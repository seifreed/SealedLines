package org.sealedlines.verify;

import android.content.res.Resources;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.TextView;

/** Pantalla del veredicto: pinta un {@link Report} y el resultado del cotejo. */
final class ReportView {
    private final View pane;
    private final LayoutInflater inflater;
    private final Resources resources;
    private Report shown;

    ReportView(View pane, LayoutInflater inflater) {
        this.pane = pane;
        this.inflater = inflater;
        this.resources = pane.getResources();
    }

    /** Referencia que la persona ha escrito para cotejar. */
    String reference() {
        return this.<EditText>find(R.id.reference_input).getText().toString();
    }

    void show(Report report, Comparison comparison) {
        if (report != shown) {
            shown = report;
            showVerdict(report);
        }
        showComparison(comparison);
    }

    private void showVerdict(Report report) {
        TextView verdict = find(R.id.verdict);
        TextView body = find(R.id.verdict_body);
        TextView code = find(R.id.verdict_code);
        boolean verified = report.status == Report.Status.VERIFIED;
        find(R.id.verified).setVisibility(verified ? View.VISIBLE : View.GONE);
        code.setVisibility(View.GONE);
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

    private void showReceipt(Report report) {
        this.<TextView>find(R.id.reference).setText(report.receiptId);
        this.<EditText>find(R.id.reference_input).setText("");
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

    /** Una posición: rótulo y, si está revelada, el texto tal como se firmó. */
    private View lineView(ViewGroup list, Report.Line line) {
        View item = inflater.inflate(R.layout.item_line, list, false);
        TextView label = item.findViewById(R.id.line_label);
        TextView text = item.findViewById(R.id.line_text);
        if (line.revealed()) {
            label.setText(
                    resources.getString(R.string.line_revealed, line.position, line.alias));
            text.setText(line.text);
        } else {
            label.setText(resources.getString(R.string.line_private, line.position));
            text.setVisibility(View.GONE);
        }
        return item;
    }

    private void showComparison(Comparison comparison) {
        TextView status = find(R.id.compare_status);
        switch (comparison.status) {
            case MATCHED:
                status.setText(R.string.compare_matched);
                break;
            case MISMATCH:
                status.setText(Texts.rejection(comparison.code));
                break;
            case UNAVAILABLE:
                status.setText(R.string.compare_unavailable);
                break;
            default:
                status.setText(null);
                break;
        }
        status.setVisibility(
                comparison.status == Comparison.Status.NONE ? View.GONE : View.VISIBLE);
    }

    private <T extends View> T find(int id) {
        return pane.findViewById(id);
    }
}
