package org.sealedlines.verify;

import android.app.Application;
import android.app.LocaleConfig;
import android.app.LocaleManager;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.LocaleList;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;

/**
 * Hilos de la aplicación, con la vida del proceso. El del núcleo atiende en
 * orden todas las llamadas al verificador y los avisos de la cámara; al no
 * terminar nunca, ningún aviso de la cámara se pierde aunque la pantalla que
 * la abrió ya no exista.
 */
public final class VerifyApplication extends Application {
    /**
     * Idiomas de la aplicación, los mismos que en el escritorio: castellano,
     * inglés, catalán, valenciano, euskera, gallego y aranés. Cada uno tiene
     * su carpeta `res/values-…`; el aranés se ofrece a cualquier occitano.
     */
    static final String LANGUAGES = "es,en,ca,ca-ES-valencia,eu,gl,oc";

    private Handler core;
    private Executor io;

    @Override
    public void onCreate() {
        super.onCreate();
        HandlerThread thread = new HandlerThread("nucleo");
        thread.start();
        core = new Handler(thread.getLooper());
        io = Executors.newCachedThreadPool();
        offerLanguages();
    }

    /**
     * Desde Android 14 los idiomas se pueden elegir en los ajustes de la
     * aplicación aunque el sistema esté en otro; antes se sigue al sistema.
     */
    private void offerLanguages() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            getSystemService(LocaleManager.class)
                    .setOverrideLocaleConfig(
                            new LocaleConfig(LocaleList.forLanguageTags(LANGUAGES)));
        }
    }

    /** Único hilo que habla con el núcleo y con la cámara. */
    Handler core() {
        return core;
    }

    /** Estado nuevo de la aplicación, con el núcleo vacío. */
    Presenter newPresenter() {
        Presenter presenter = new Presenter(new NativeEngine(), io, core::post, getMainExecutor());
        presenter.home();
        return presenter;
    }
}
