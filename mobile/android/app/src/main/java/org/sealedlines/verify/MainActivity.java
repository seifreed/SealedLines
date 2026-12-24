package org.sealedlines.verify;

import android.Manifest;
import android.app.Activity;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.view.autofill.AutofillManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.TextView;

/**
 * Única actividad de SealedLines Verify. Recibe lo que hace la persona y lo
 * que le entrega el sistema (archivo, permiso, «atrás») y lo pasa al
 * {@link Presenter}; lo que este decide lo pinta {@link Screens}. No verifica
 * ni guarda nada.
 */
public final class MainActivity extends Activity implements Presenter.View {
    private static final int REQUEST_OPEN = 1;
    static final int REQUEST_CAMERA = 2;

    private Presenter presenter;
    private Screens screens;
    private BackNavigation back;
    private boolean foreground;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // El contenido no aparece en capturas ni en la vista de aplicaciones recientes.
        getWindow()
                .setFlags(
                        WindowManager.LayoutParams.FLAG_SECURE,
                        WindowManager.LayoutParams.FLAG_SECURE);
        setContentView(R.layout.activity_main);
        VerifyApplication application = (VerifyApplication) getApplication();
        // El estado sobrevive al giro de pantalla en memoria; nunca se escribe
        // en el estado guardado ni en disco.
        Object retained = getLastNonConfigurationInstance();
        presenter =
                retained instanceof Presenter ? (Presenter) retained : application.newPresenter();
        screens = new Screens(this, application.core(), presenter);
        back = new BackNavigation(this, presenter::back);
        findViewById(R.id.open_file).setOnClickListener(view -> chooseFile());
        findViewById(R.id.scan_codes).setOnClickListener(view -> requestScan());
        findViewById(R.id.scan_cancel).setOnClickListener(view -> presenter.home());
        findViewById(R.id.again).setOnClickListener(view -> presenter.home());
        findViewById(R.id.compare).setOnClickListener(view -> presenter.compare());
        this.<TextView>findViewById(R.id.reference_input)
                .setOnEditorActionListener((view, action, event) -> onEditorAction(view, action));
        new LanguageMenu(this).attach();
        presenter.attach(this);
        if (savedInstanceState == null) {
            openFromIntent(getIntent());
        }
    }

    /**
     * Esta ventana no tiene servicio de autorrelleno, igual que en un
     * dispositivo sin él. Nada de lo que enseña se rellena solo, y una sesión
     * de autorrelleno (también la del «autorrelleno aumentado», que se abre al
     * tocar un campo aunque esté marcado como no importante) entrega al
     * servicio de otra aplicación la estructura de la pantalla con su texto:
     * el recibo y los mensajes revelados. Sin gestor, ninguna vista la abre.
     */
    @Override
    public Object getSystemService(String name) {
        return name.equals(getSystemServiceName(AutofillManager.class))
                ? null
                : super.getSystemService(name);
    }

    @Override
    public Object onRetainNonConfigurationInstance() {
        return presenter;
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        openFromIntent(intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        foreground = true;
        render(presenter.state());
    }

    @Override
    protected void onPause() {
        super.onPause();
        foreground = false;
        if (isChangingConfigurations()) {
            // Giro de pantalla: la cámara se suelta y la lectura sigue después.
            render(presenter.state());
        } else {
            presenter.leave();
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        presenter.detach();
        if (!isChangingConfigurations()) {
            presenter.close();
        }
    }

    @Override
    public void render(ViewState state) {
        screens.render(state, foreground);
        back.setEnabled(state.screen != ViewState.Screen.HOME);
    }

    @Override
    public boolean onKeyUp(int keyCode, KeyEvent event) {
        return back.onKeyUp(keyCode, event) || super.onKeyUp(keyCode, event);
    }

    // --- Entrada: archivo -------------------------------------------------

    private void chooseFile() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        startActivityForResult(intent, REQUEST_OPEN);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == REQUEST_OPEN && result == RESULT_OK && data != null) {
            open(data.getData());
        }
    }

    /**
     * «Abrir con» de otra aplicación. Cuando la pantalla se cerró y la persona
     * vuelve desde la lista de recientes, el sistema repite el mismo «Abrir
     * con» marcado como venido del historial: ese ya se atendió y no se abre
     * otra vez, ni para enseñar un veredicto que se cerró ni para avisar de un
     * archivo que ya no se deja leer.
     */
    private void openFromIntent(Intent intent) {
        if (intent == null || !Intent.ACTION_VIEW.equals(intent.getAction())) {
            return;
        }
        if ((intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            open(intent.getData());
        }
    }

    /**
     * Solo se lee un documento que otra aplicación entrega (`content:`). La
     * actividad está exportada y cualquiera puede nombrarle otra cosa, como
     * una ruta `file:`, que se leería con los permisos de esta aplicación: eso
     * es un archivo que no se pudo abrir.
     */
    private void open(Uri uri) {
        if (uri != null) {
            ContentResolver resolver = getApplicationContext().getContentResolver();
            boolean handedOver = ContentResolver.SCHEME_CONTENT.equals(uri.getScheme());
            presenter.open(
                    new DocumentReader(() -> handedOver ? resolver.openInputStream(uri) : null));
        }
    }

    // --- Entrada: cámara --------------------------------------------------

    private void requestScan() {
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            presenter.scan();
        } else {
            requestPermissions(new String[] {Manifest.permission.CAMERA}, REQUEST_CAMERA);
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        // Sin resultados nadie ha contestado: la petición se retiró (llegó un
        // «Abrir con», o se pidió dos veces seguidas) y la pantalla sigue como
        // esté, también si ya comprueba el archivo que la interrumpió.
        if (request != REQUEST_CAMERA || results.length == 0) {
            return;
        }
        if (results[0] == PackageManager.PERMISSION_GRANTED) {
            presenter.scan();
        } else {
            presenter.cameraDenied();
        }
    }

    // --- Cotejo -----------------------------------------------------------

    /** «Hecho» en el teclado coteja y lo cierra. `true` si la acción se atendió. */
    private boolean onEditorAction(TextView view, int action) {
        if (action != EditorInfo.IME_ACTION_DONE) {
            return false;
        }
        presenter.compare();
        getSystemService(InputMethodManager.class)
                .hideSoftInputFromWindow(view.getWindowToken(), 0);
        return true;
    }
}
