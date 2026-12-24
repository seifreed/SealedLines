package org.sealedlines.verify;

import static org.junit.Assert.assertEquals;

import android.app.Instrumentation;
import android.view.View;
import android.widget.TextView;
import androidx.test.platform.app.InstrumentationRegistry;
import org.junit.Before;
import org.junit.Test;

/**
 * Hallazgo 24 de la cuarta auditoría: un rótulo que es región viva se anuncia
 * cada vez que se escribe en él, así que el mismo texto solo se escribe una vez.
 */
public class LabelsTest {
    private final Instrumentation instrumentation = InstrumentationRegistry.getInstrumentation();
    private final int[] written = new int[1];
    private TextView label;

    @Before
    public void createLabel() {
        instrumentation.runOnMainSync(
                () -> {
                    label = new TextView(instrumentation.getTargetContext());
                    label.setVisibility(View.GONE);
                    label.addTextChangedListener(new Written(written));
                });
    }

    private void onMain(Runnable action) {
        instrumentation.runOnMainSync(action);
    }

    @Test
    public void sameTextIsWrittenOnce() {
        onMain(
                () -> {
                    Labels.set(label, "Tramas recibidas: 1 de 8");
                    Labels.set(label, "Tramas recibidas: 1 de 8");
                    Labels.set(label, new StringBuilder("Tramas recibidas: 1 de 8"));
                });

        assertEquals(1, written[0]);
        assertEquals(View.VISIBLE, label.getVisibility());
    }

    @Test
    public void anotherTextIsWrittenAgain() {
        onMain(
                () -> {
                    Labels.set(label, "Tramas recibidas: 1 de 8");
                    Labels.set(label, "Tramas recibidas: 2 de 8");
                });

        assertEquals(2, written[0]);
        assertEquals("Tramas recibidas: 2 de 8", label.getText().toString());
    }

    @Test
    public void sameResourceIsWrittenOnce() {
        onMain(
                () -> {
                    Labels.set(label, R.string.scan_waiting);
                    Labels.set(label, R.string.scan_waiting);
                });

        assertEquals(1, written[0]);
        assertEquals(
                instrumentation.getTargetContext().getString(R.string.scan_waiting),
                label.getText().toString());
    }

    @Test
    public void noTextHidesAndEmptiesTheLabelOnce() {
        onMain(
                () -> {
                    Labels.set(label, R.string.working);
                    Labels.set(label, 0);
                    Labels.set(label, 0);
                    Labels.set(label, (CharSequence) null);
                });

        assertEquals(2, written[0]);
        assertEquals("", label.getText().toString());
        assertEquals(View.GONE, label.getVisibility());
    }

    @Test
    public void labelThatNeverHadTextStaysHiddenWithoutBeingWritten() {
        onMain(() -> Labels.set(label, 0));

        assertEquals(0, written[0]);
        assertEquals(View.GONE, label.getVisibility());
    }
}
