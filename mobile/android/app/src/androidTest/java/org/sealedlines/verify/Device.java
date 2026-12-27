package org.sealedlines.verify;

import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.app.Activity;
import android.app.Application;
import android.app.Instrumentation;
import android.app.LocaleManager;
import android.app.UiAutomation;
import android.content.Intent;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.LocaleList;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.view.Display;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Supplier;

/**
 * La aplicación en marcha en el dispositivo, vista desde una prueba: la abre,
 * espera a lo que pinta, gira la pantalla y la cierra. Solo usa la
 * instrumentación de la plataforma.
 */
final class Device implements Application.ActivityLifecycleCallbacks {
    /** Plazo de toda espera de una prueba en dispositivo. */
    static final long TIMEOUT_MILLIS = 20_000;
    private static final long STEP_MILLIS = 50;
    /** Lo que el giro natural debe durar seguido para darlo por asentado. */
    private static final long STABLE_MILLIS = 300;
    /** Cada cuánto se vuelve a cerrar lo que el sistema tenga encima mientras se espera el foco. */
    private static final long DISMISS_MILLIS = 2_000;

    final Instrumentation instrumentation = InstrumentationRegistry.getInstrumentation();
    final VerifyApplication application =
            (VerifyApplication) instrumentation.getTargetContext().getApplicationContext();
    private final UiAutomation automation = instrumentation.getUiAutomation();
    /** La actividad que está delante ahora mismo; cambia al girar. */
    private volatile MainActivity resumed;
    private volatile int created;
    /** Actividades sin destruir. Solo en el hilo principal. */
    private final List<Activity> live = new ArrayList<>();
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

    /**
     * Abre la aplicación como la abre el sistema al elegirla en la lista de
     * recientes cuando su pantalla ya se había cerrado: con el mismo «Abrir
     * con» de entonces, marcado como repetido desde el historial.
     */
    MainActivity viewFromRecents(Uri document) {
        return start(
                new Intent(Intent.ACTION_VIEW)
                        .setData(document)
                        .addFlags(Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY));
    }

    /**
     * Abre la aplicación con un `Intent` explícito que trae un documento pero
     * no es «Abrir con»: otra acción, o ninguna.
     *
     * @param action acción del `Intent`, o `null` para no ponerle ninguna
     */
    MainActivity hand(String action, Uri document) {
        return start(new Intent(action).setData(document));
    }

    private MainActivity start(Intent intent) {
        intent.setClass(instrumentation.getTargetContext(), MainActivity.class);
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        // Un diálogo del sistema («… no responde») puede aparecer en cualquier
        // momento de una ejecución larga, no solo antes de la primera prueba:
        // se cierra antes de abrir cada actividad.
        closeSystemDialogs();
        // La instancia que devuelve `startActivitySync` no es de fiar: si el
        // sistema aún tiene un giro pendiente, la destruye y crea otra. Se
        // espera a la que quede delante, sea cual sea, y se devuelve esa.
        instrumentation.startActivitySync(intent);
        return awaitFront("la actividad no llegó a estar delante");
    }

    /**
     * Espera a que haya una actividad delante y asentada: sin destruir, ya
     * dibujada y con el mismo giro que la pantalla. Devuelve la vigente.
     */
    private MainActivity awaitFront(String otherwise) {
        AtomicReference<MainActivity> front = new AtomicReference<>();
        await(
                () -> otherwise + "; " + state(),
                () -> {
                    MainActivity current = resumed;
                    front.set(current);
                    return current != null && settled(current, screenRotation());
                });
        return front.get();
    }

    /**
     * Cierra los diálogos que el sistema tenga encima de la aplicación: el de
     * «… no responde» de otra aplicación se queda con el foco de la ventana y
     * con la tecla «atrás». Si no hay ninguno, no hace nada.
     */
    private void closeSystemDialogs() {
        shell("am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS");
    }

    /** Ejecuta una orden del sistema como la ejecutaría `adb shell` y devuelve su salida. */
    private String shell(String command) {
        ByteArrayOutputStream answer = new ByteArrayOutputStream();
        try (InputStream output =
                new ParcelFileDescriptor.AutoCloseInputStream(
                        automation.executeShellCommand(command))) {
            byte[] chunk = new byte[4096];
            for (int read = output.read(chunk); read != -1; read = output.read(chunk)) {
                answer.write(chunk, 0, read);
            }
            return answer.toString(StandardCharsets.UTF_8.name());
        } catch (IOException e) {
            throw new AssertionError("no se pudo ejecutar «" + command + "»", e);
        }
    }

    /** Quién tiene el foco según el sistema: va en el mensaje cuando la aplicación no lo consigue. */
    private String focusHolder() {
        StringBuilder holder = new StringBuilder();
        for (String line : shell("dumpsys window").split("\n")) {
            if (line.contains("mCurrentFocus") || line.contains("mFocusedApp")) {
                holder.append(line.trim()).append("; ");
            }
        }
        return holder.length() == 0 ? "el sistema no lo dice; " : holder.toString();
    }

    /**
     * Espera a que la ventana de la actividad de delante tenga el foco: sin él
     * no le llega una tecla ni se deja leer el portapapeles. Mientras no lo
     * tenga, cierra de vez en cuando lo que el sistema le haya puesto encima.
     * Si no llega, el fallo dice quién lo tiene.
     */
    void awaitFocus() {
        long deadline = SystemClock.uptimeMillis() + TIMEOUT_MILLIS;
        long dismissed = SystemClock.uptimeMillis();
        while (!holds(() -> activity().hasWindowFocus())) {
            long now = SystemClock.uptimeMillis();
            if (now >= deadline) {
                throw new AssertionError(
                        "la ventana no llegó a tener el foco; " + focusHolder() + state());
            }
            if (now - dismissed >= DISMISS_MILLIS) {
                closeSystemDialogs();
                dismissed = now;
            }
            SystemClock.sleep(STEP_MILLIS);
        }
        instrumentation.waitForIdleSync();
    }

    /**
     * «Atrás», como tecla. La tecla va a la ventana que tenga el foco, sea de
     * quien sea: se espera a que sea la de la aplicación antes de enviarla.
     */
    void back() {
        awaitFocus();
        instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);
    }

    /** Solo en el hilo principal. */
    private static boolean settled(MainActivity activity, int rotation) {
        View root = activity.findViewById(R.id.root);
        return !activity.isDestroyed()
                && !activity.isFinishing()
                && root != null
                && root.getDisplay() != null
                && root.getDisplay().getRotation() == rotation
                && root.isLaidOut()
                && !root.isLayoutRequested();
    }

    /** Giro de la pantalla según el sistema, haya o no una actividad delante. */
    private int screenRotation() {
        return application
                .getSystemService(DisplayManager.class)
                .getDisplay(Display.DEFAULT_DISPLAY)
                .getRotation();
    }

    /** Lo que hay cuando una espera se agota: va en el mensaje del fallo. */
    private String state() {
        return onMain(
                () ->
                        "giro de la pantalla "
                                + screenRotation()
                                + ", actividades sin destruir "
                                + live.size()
                                + ", delante "
                                + (resumed == null ? "ninguna" : "una"));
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

    /** Lee algo en el hilo principal; un fallo de la lectura falla aquí, en la prueba. */
    <T> T onMain(Callable<T> read) {
        AtomicReference<T> value = new AtomicReference<>();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        instrumentation.runOnMainSync(
                () -> {
                    try {
                        value.set(read.call());
                    } catch (Exception | AssertionError e) {
                        failure.set(e);
                    }
                });
        if (failure.get() != null) {
            throw new AssertionError(failure.get().getMessage(), failure.get());
        }
        return value.get();
    }

    /**
     * Espera a que se cumpla una condición, comprobada en el hilo principal.
     * Mientras no haya ninguna actividad delante (entre dos giros, o al recibir
     * otro documento) la condición aún no se cumple.
     */
    void await(String otherwise, Callable<Boolean> condition) {
        await(() -> otherwise, condition);
    }

    /** @param otherwise lo que se dice si no se cumple, escrito al agotarse el plazo */
    private void await(Supplier<String> otherwise, Callable<Boolean> condition) {
        long deadline = SystemClock.uptimeMillis() + TIMEOUT_MILLIS;
        while (!holds(condition)) {
            if (SystemClock.uptimeMillis() >= deadline) {
                throw new AssertionError(otherwise.get());
            }
            SystemClock.sleep(STEP_MILLIS);
        }
        instrumentation.waitForIdleSync();
    }

    private boolean holds(Callable<Boolean> condition) {
        try {
            return onMain(condition);
        } catch (AssertionError e) {
            return false;
        }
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

    /**
     * Texto de un recurso en el idioma de la pantalla. Al recibir otro
     * documento la actividad cede el primer plano un momento: se espera a que
     * vuelva a haber una delante.
     */
    String string(int resource, Object... arguments) {
        AtomicReference<MainActivity> front = new AtomicReference<>();
        await(
                "no hay ninguna actividad delante",
                () -> {
                    front.set(resumed);
                    return front.get() != null;
                });
        return front.get().getString(resource, arguments);
    }

    /**
     * Todo el texto que guardan las vistas de la ventana, estén a la vista u
     * ocultas: lo escrito, las sugerencias y lo que se lee a la accesibilidad.
     */
    String retained() {
        return onMain(
                () -> {
                    StringBuilder all = new StringBuilder();
                    collect(activity().getWindow().getDecorView(), all);
                    return all.toString();
                });
    }

    private static void collect(View view, StringBuilder all) {
        if (view instanceof TextView) {
            TextView label = (TextView) view;
            all.append(label.getText()).append('\n').append(label.getHint()).append('\n');
        }
        all.append(view.getContentDescription()).append('\n');
        all.append(view.getAccessibilityPaneTitle()).append('\n');
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                collect(group.getChildAt(i), all);
            }
        }
    }

    void awaitShown(int id) {
        await("no llegó a verse " + name(id), () -> activity().findViewById(id).isShown());
    }

    void awaitText(int id, String expected) {
        await(
                () -> "«" + expected + "» no llegó a " + name(id) + "; hay «" + text(id) + "»",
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
                () -> "la pantalla no llegó a girar a " + rotation + "; " + state(),
                () -> {
                    MainActivity current = resumed;
                    return current != null
                            && screenRotation() == rotation
                            && settled(current, rotation);
                });
    }

    /**
     * La pantalla está en su giro natural y sigue en él un momento después:
     * un giro a medias pasa por él sin quedarse. Sin actividades propias no hay
     * otra señal de que el sistema haya terminado.
     */
    private void awaitUpright(String otherwise) {
        long[] since = {-1};
        await(
                () -> otherwise + "; " + state(),
                () -> {
                    long now = SystemClock.uptimeMillis();
                    if (screenRotation() != Surface.ROTATION_0 || !live.isEmpty()) {
                        since[0] = -1;
                        return false;
                    }
                    if (since[0] < 0) {
                        since[0] = now;
                    }
                    return now - since[0] >= STABLE_MILLIS;
                });
    }

    /** Cierra lo que la prueba abrió y deja el dispositivo como estaba. */
    void close() {
        // También la que esté a medio volver delante tras recibir otro documento.
        instrumentation.runOnMainSync(() -> new ArrayList<>(live).forEach(Activity::finish));
        await("la actividad no llegó a cerrarse", () -> resumed == null && live.isEmpty());
        if (rotated) {
            // El giro se pide y se cumple más tarde. Soltarlo antes de que la
            // pantalla haya vuelto deja al sistema con el último giro aplicado,
            // y la vuelta llega cuando la prueba siguiente ya ha abierto su
            // actividad, que se destruye y se crea otra vez.
            assertTrue(automation.setRotation(UiAutomation.ROTATION_FREEZE_0));
            awaitUpright("la pantalla no volvió a su giro natural");
            assertTrue(automation.setRotation(UiAutomation.ROTATION_UNFREEZE));
            awaitUpright("la pantalla no se quedó en su giro natural al soltarla");
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            // El idioma por aplicación lo guarda el sistema: se devuelve al suyo.
            application
                    .getSystemService(LocaleManager.class)
                    .setApplicationLocales(LocaleList.getEmptyLocaleList());
        }
        application.unregisterActivityLifecycleCallbacks(this);
        use(new NativeEngine());
    }

    @Override
    public void onActivityCreated(Activity activity, Bundle state) {
        created++;
        live.add(activity);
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
        live.remove(activity);
    }

    @Override
    public void onActivityStarted(Activity activity) {}

    @Override
    public void onActivityStopped(Activity activity) {}

    @Override
    public void onActivitySaveInstanceState(Activity activity, Bundle state) {}
}
