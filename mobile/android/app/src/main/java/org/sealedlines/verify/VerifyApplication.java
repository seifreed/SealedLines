package org.sealedlines.verify;

import android.app.Application;
import android.app.LocaleConfig;
import android.app.LocaleManager;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.LocaleList;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Hilos de la aplicación, con la vida del proceso. El del núcleo atiende en
 * orden todas las llamadas al verificador y los avisos de la cámara; al no
 * terminar nunca, ningún aviso de la cámara se pierde aunque la pantalla que
 * la abrió ya no exista.
 */
public final class VerifyApplication extends Application {
    private Handler core;
    private Executor io;
    private Presenter.Engine engine = new NativeEngine();
    /** Peticiones a la sesión del núcleo, que es una sola en todo el proceso. */
    private final AtomicLong requests = new AtomicLong();

    @Override
    public void onCreate() {
        super.onCreate();
        HandlerThread thread = new HandlerThread("nucleo");
        thread.start();
        core = new Handler(thread.getLooper());
        io = ReadPool.create();
        offerLanguages();
    }

    /**
     * Desde Android 14 los ajustes de la aplicación ofrecen estos idiomas
     * aunque el sistema esté en otro. Además está el selector del inicio.
     */
    private void offerLanguages() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            getSystemService(LocaleManager.class)
                    .setOverrideLocaleConfig(
                            new LocaleConfig(LocaleList.forLanguageTags(Languages.offered())));
        }
    }

    /** Único hilo que habla con el núcleo y con la cámara. */
    Handler core() {
        return core;
    }

    /**
     * Cambia el verificador de los estados que se creen después. La aplicación
     * no lo llama nunca: es la costura por la que las pruebas en dispositivo
     * inyectan respuestas que el núcleo real no da. En el hilo principal.
     */
    void engine(Presenter.Engine replacement) {
        engine = replacement;
    }

    /** Estado nuevo de la aplicación, con el núcleo vacío. */
    Presenter newPresenter() {
        Presenter presenter =
                new Presenter(
                        engine,
                        requests,
                        io,
                        core::post,
                        getMainExecutor(),
                        NativeDiagnostics::record);
        presenter.home();
        return presenter;
    }
}
