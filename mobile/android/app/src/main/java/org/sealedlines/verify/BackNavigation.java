package org.sealedlines.verify;

import android.app.Activity;
import android.os.Build;
import android.view.KeyEvent;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.util.function.BooleanSupplier;

/**
 * «Atrás» vuelve al inicio desde la lectura y desde el veredicto; en el inicio
 * lo atiende el sistema y sale de la aplicación.
 *
 * <p>Desde Android 16 el sistema avisa a las aplicaciones que lo tienen por
 * destino mediante {@link OnBackInvokedCallback} y ya no envía la tecla. El
 * aviso solo está registrado mientras hay adónde volver: así el gesto de salir
 * conserva su animación. En Android 10 a 15 «atrás» llega como tecla.
 */
final class BackNavigation {
    private final Activity activity;
    private final BooleanSupplier goBack;
    private OnBackInvokedCallback callback;

    /** @param goBack vuelve atrás; `false` si no había adónde */
    BackNavigation(Activity activity, BooleanSupplier goBack) {
        this.activity = activity;
        this.goBack = goBack;
    }

    /** Indica si hay una pantalla a la que volver. */
    void setEnabled(boolean enabled) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA || enabled == (callback != null)) {
            return;
        }
        OnBackInvokedDispatcher dispatcher = activity.getOnBackInvokedDispatcher();
        if (enabled) {
            callback = goBack::getAsBoolean;
            dispatcher.registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
        } else {
            dispatcher.unregisterOnBackInvokedCallback(callback);
            callback = null;
        }
    }

    /** Tecla soltada en Android 10 a 15. `true` si era «atrás» y se atendió. */
    boolean onKeyUp(int keyCode, KeyEvent event) {
        return keyCode == KeyEvent.KEYCODE_BACK
                && event.isTracking()
                && !event.isCanceled()
                && goBack.getAsBoolean();
    }
}
