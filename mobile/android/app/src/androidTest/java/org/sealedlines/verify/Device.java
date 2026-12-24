package org.sealedlines.verify;

import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.app.Activity;
import android.app.Application;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.View;
import android.widget.TextView;
import androidx.test.platform.app.InstrumentationRegistry;
import java.util.concurrent.Callable;
import java.util.concurrent.atomic.AtomicReference;

/**
 * La aplicación en marcha en el dispositivo, vista desde una prueba: la abre,
 * espera a lo que pinta, gira la pantalla y la cierra. Solo usa la
 * instrumentación de la plataforma.
 */
final class Device implements Application.ActivityLifecycleCallbacks {
    private static final long TIMEOUT_MILLIS = 20_000;
    private static final long STEP_MILLIS = 50;

    final Instrumentation instrumentation = InstrumentationRegistry.getInstrumentation();
    final VerifyApplication application =
            (VerifyApplication) instrumentation.getTargetContext().getApplicationContext();
    private final UiAutomation automation = instrumentation.getUiAutomation();
    /** La actividad que está delante ahora mismo; cambia al girar. */
    private volatile MainActivity resumed;
    private volatile int created;
    private volatile int alive;
    private boolean rotated;

    Device() {
        application.registerActivityLifecycleCallbacks(this);
    }

    /** Sustituye el verificador de las actividades que se abran después. */
    void use(Presenter.Engine engine) {
        instrumentation.runOnMainSync(() -> application.engine(engine));
    }

    /** Abre la aplicación desde su icono. */
    MainActivity launch() {
        return start(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER));
    }

    /** Abre la aplicación como «Abrir con» de un documento de otra aplicación. */
    MainActivity view(Uri document) {
        return start(new Intent(Intent.ACTION_VIEW).setData(document));
    }

    private MainActivity start(Intent intent) {
        intent.setClass(instrumentation.getTargetContext(), MainActivity.class);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        MainActivity activity = (MainActivity) instrumentation.startActivitySync(intent);
        await("la actividad no llegó a estar delante", () -> resumed == activity);
        return activity;
    }

    /** La actividad que está delante. */
    MainActivity activity() {
        MainActivity current = resumed;
        assertNotNull("No hay ninguna actividad delante", current);
        return current;
    }

    /** No queda ninguna actividad delante: la aplicación ha cedido la pantalla. */
    void awaitGone() {
        await("la aplicación sigue delante", () -> resumed == null);
    }

    /** Actividades creadas desde que empezó la prueba: una más por cada giro que recrea. */
    int created() {
        return created;
    }

    <T> T onMain(Callable<T> read) {
        AtomicReference<T> value = new AtomicReference<>();
        AtomicReference<Exception> failure = new AtomicReference<>();
        instrumentation.runOnMainSync(
                () -> {
                    try {
                        value.set(read.call());
                    } catch (Exception e) {
                        failure.set(e);
                    }
                });
        if (failure.get() != null) {
            throw new AssertionError(failure.get());
        }
        return value.get();
    }

    /** Espera a que se cumpla una condición, comprobada en el hilo principal. */
    void await(String otherwise, Callable<Boolean> condition) {
        long deadline = SystemClock.uptimeMillis() + TIMEOUT_MILLIS;
        while (!onMain(condition)) {
            assertTrue(otherwise, SystemClock.uptimeMillis() < deadline);
            SystemClock.sleep(STEP_MILLIS);
        }
        instrumentation.waitForIdleSync();
    }

    /** La condición sigue sin cumplirse pasado un rato. */
    void never(String otherwise, long millis, Callable<Boolean> condition) {
        long deadline = SystemClock.uptimeMillis() + millis;
        while (SystemClock.uptimeMillis() < deadline) {
            assertTrue(otherwise, !onMain(condition));
            SystemClock.sleep(STEP_MILLIS);
        }
    }

    boolean visible(int id) {
        return onMain(() -> activity().findViewById(id).isShown());
    }

    String text(int id) {
        return onMain(() -> activity().<TextView>findViewById(id).getText().toString());
    }

    String string(int resource, Object... arguments) {
        return activity().getString(resource, arguments);
    }

    void awaitShown(int id) {
        await("no llegó a verse " + name(id), () -> activity().findViewById(id).isShown());
    }

    void awaitText(int id, String expected) {
        await(
                "«" + expected + "» no llegó a " + name(id) + "; hay «" + text(id) + "»",
                () -> {
                    TextView view = activity().findViewById(id);
                    return view.isShown() && view.getText().toString().equals(expected);
                });
    }

    private String name(int id) {
        return application.getResources().getResourceEntryName(id);
    }

    void click(int id) {
        instrumentation.runOnMainSync(
                () -> assertTrue(activity().findViewById(id).performClick()));
        instrumentation.waitForIdleSync();
    }

    void type(int id, String text) {
        instrumentation.runOnMainSync(() -> activity().<TextView>findViewById(id).setText(text));
        instrumentation.waitForIdleSync();
    }

    /**
     * Gira la pantalla y espera a que la actividad que quede delante la vea
     * girada. Media vuelta no cambia la configuración y no recrea la actividad.
     *
     * @param rotation `Surface.ROTATION_0` a `ROTATION_270`
     */
    void rotate(int rotation) {
        rotated = true;
        assertTrue(automation.setRotation(rotation));
        await(
                "la pantalla no llegó a girar",
                () -> {
                    MainActivity current = resumed;
                    View root = current == null ? null : current.findViewById(R.id.root);
                    return root != null
                            && root.getDisplay() != null
                            && root.getDisplay().getRotation() == rotation
                            && root.isLaidOut()
                            && !root.isLayoutRequested();
                });
    }

    /** Cierra lo que la prueba abrió y deja el dispositivo como estaba. */
    void close() {
        MainActivity current = resumed;
        if (current != null) {
            instrumentation.runOnMainSync(current::finish);
        }
        await("la actividad no llegó a cerrarse", () -> resumed == null && alive == 0);
        if (rotated) {
            automation.setRotation(UiAutomation.ROTATION_FREEZE_0);
            automation.setRotation(UiAutomation.ROTATION_UNFREEZE);
        }
        application.unregisterActivityLifecycleCallbacks(this);
        use(new NativeEngine());
    }

    @Override
    public void onActivityCreated(Activity activity, Bundle state) {
        created++;
        alive++;
    }

    @Override
    public void onActivityResumed(Activity activity) {
        resumed = (MainActivity) activity;
    }

    @Override
    public void onActivityPaused(Activity activity) {
        if (resumed == activity) {
            resumed = null;
        }
    }

    @Override
    public void onActivityDestroyed(Activity activity) {
        alive--;
    }

    @Override
    public void onActivityStarted(Activity activity) {}

    @Override
    public void onActivityStopped(Activity activity) {}

    @Override
    public void onActivitySaveInstanceState(Activity activity, Bundle state) {}
}
