package org.sealedlines.verify;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Resources;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Única pantalla de SealedLines Verify: inicio, lectura con la cámara y
 * veredicto. Presenta lo que devuelve el núcleo Rust; no verifica ni guarda.
 * Se navega con los botones de la pantalla; «atrás» sale de la aplicación.
 */
public final class MainActivity extends Activity implements Scanner.Listener {
    private static final int REQUEST_OPEN = 1;
    private static final int REQUEST_CAMERA = 2;

    // Veredicto a la vista. Vive en la memoria del proceso para sobrevivir a un
    // giro de pantalla; nunca se escribe en el estado guardado ni en disco.
    private static String shownReport;
    private static String shownComparison;

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private Scanner scanner;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // El contenido no aparece en capturas ni en la vista de aplicaciones recientes.
        getWindow()
                .setFlags(
                        WindowManager.LayoutParams.FLAG_SECURE,
                        WindowManager.LayoutParams.FLAG_SECURE);
        setContentView(R.layout.activity_main);
        findViewById(R.id.open_file).setOnClickListener(view -> chooseFile());
        findViewById(R.id.scan_codes).setOnClickListener(view -> requestScan());
        findViewById(R.id.scan_cancel).setOnClickListener(view -> showHome(null));
        findViewById(R.id.again).setOnClickListener(view -> showHome(null));
        findViewById(R.id.compare).setOnClickListener(view -> compare());
        this.<EditText>findViewById(R.id.reference_input)
                .setOnEditorActionListener(
                        (view, action, event) -> {
                            if (action == EditorInfo.IME_ACTION_DONE) {
                                compare();
                            }
                            return false;
                        });
        if (savedInstanceState == null) {
            forget();
            openFromIntent(getIntent());
        } else if (shownReport != null) {
            showReport(shownReport);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        openFromIntent(intent);
    }

    @Override
    protected void onPause() {
        super.onPause();
        // La cámara solo está encendida con la pantalla de lectura delante.
        if (scanner != null) {
            showHome(null);
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        worker.shutdown();
        if (isFinishing()) {
            forget();
        }
    }

    private static void forget() {
        shownReport = null;
        shownComparison = null;
        Core.reset();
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
            openUri(data.getData());
        }
    }

    private void openFromIntent(Intent intent) {
        if (intent != null && Intent.ACTION_VIEW.equals(intent.getAction())) {
            openUri(intent.getData());
        }
    }

    /** Lee el archivo fuera del hilo principal y enseña el veredicto del núcleo. */
    private void openUri(Uri uri) {
        if (uri == null) {
            return;
        }
        showHome(getString(R.string.working));
        worker.execute(
                () -> {
                    String report;
                    try {
                        report = Core.openFile(read(uri));
                    } catch (IOException | SecurityException e) {
                        report = null;
                    }
                    String shown = report;
                    runOnUiThread(
                            () -> {
                                if (shown == null) {
                                    showHome(getString(R.string.file_unreadable));
                                } else {
                                    showReport(shown);
                                }
                            });
                });
    }

    /** Bytes del archivo, hasta el máximo que fija el núcleo. */
    private byte[] read(Uri uri) throws IOException {
        int limit = Core.fileLimit();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream input = getContentResolver().openInputStream(uri)) {
            if (input == null) {
                throw new IOException();
            }
            byte[] chunk = new byte[8192];
            int read;
            while (bytes.size() < limit
                    && (read = input.read(chunk, 0, Math.min(chunk.length, limit - bytes.size())))
                            != -1) {
                bytes.write(chunk, 0, read);
            }
        }
        return bytes.toByteArray();
    }

    // --- Entrada: cámara --------------------------------------------------

    private void requestScan() {
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            showScan();
        } else {
            requestPermissions(new String[] {Manifest.permission.CAMERA}, REQUEST_CAMERA);
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request != REQUEST_CAMERA) {
            return;
        }
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            showScan();
        } else {
            showHome(getString(R.string.camera_denied));
        }
    }

    @Override
    public void onScan(JSONObject scan) {
        TextView status = findViewById(R.id.scan_status);
        switch (scan.optString("status")) {
            case "partial":
                status.setText(
                        getString(
                                R.string.scan_progress,
                                scan.optInt("received"),
                                scan.optInt("total")));
                break;
            case "notice":
                status.setText(scan.optString("message"));
                break;
            case "complete":
                JSONObject report = scan.optJSONObject("report");
                if (report != null) {
                    showReport(report.toString());
                }
                break;
            default:
                // Imagen sin códigos: se conserva el último progreso.
                break;
        }
    }

    @Override
    public void onUnavailable() {
        showHome(getString(R.string.camera_unavailable));
    }

    // --- Pantallas --------------------------------------------------------

    private void show(int visible) {
        if (scanner != null) {
            scanner.close();
            scanner = null;
        }
        for (int id : new int[] {R.id.home, R.id.scan, R.id.result}) {
            findViewById(id).setVisibility(id == visible ? View.VISIBLE : View.GONE);
        }
    }

    /** Inicio: olvida el veredicto anterior. `status` es un aviso opcional. */
    private void showHome(String status) {
        forget();
        show(R.id.home);
        TextView view = findViewById(R.id.home_status);
        view.setText(status);
        view.setVisibility(status == null ? View.GONE : View.VISIBLE);
    }

    private void showScan() {
        forget();
        show(R.id.scan);
        this.<TextView>findViewById(R.id.scan_status).setText(R.string.scan_waiting);
        FrameLayout preview = findViewById(R.id.preview);
        scanner = new Scanner(this, preview, this);
        scanner.open();
    }

    private void showReport(String json) {
        JSONObject report;
        try {
            report = new JSONObject(json);
        } catch (JSONException e) {
            showHome(getString(R.string.file_unreadable));
            return;
        }
        shownReport = json;
        show(R.id.result);
        TextView verdict = findViewById(R.id.verdict);
        TextView body = findViewById(R.id.verdict_body);
        TextView code = findViewById(R.id.verdict_code);
        View verified = findViewById(R.id.verified);
        String status = report.optString("status");
        boolean isVerified = "verified".equals(status);
        verified.setVisibility(isVerified ? View.VISIBLE : View.GONE);
        code.setVisibility(View.GONE);
        if (isVerified) {
            verdict.setText(R.string.verified_title);
            body.setText(R.string.verified_body);
            showVerified(report);
        } else if ("unsupported".equals(status)) {
            verdict.setText(R.string.unsupported_title);
            body.setText(report.optString("message"));
        } else {
            verdict.setText(R.string.rejected_title);
            body.setText(report.optString("message"));
            code.setText(getString(R.string.error_code, report.optString("code")));
            code.setVisibility(View.VISIBLE);
        }
        findViewById(R.id.result).setAccessibilityPaneTitle(verdict.getText());
        findViewById(R.id.result).scrollTo(0, 0);
    }

    private void showVerified(JSONObject report) {
        this.<TextView>findViewById(R.id.reference).setText(report.optString("receiptId"));
        this.<EditText>findViewById(R.id.reference_input).setText("");
        showComparison(shownComparison);
        LinearLayout list = findViewById(R.id.lines);
        list.removeAllViews();
        JSONArray lines = report.optJSONArray("lines");
        int revealed = 0;
        int total = lines == null ? 0 : lines.length();
        for (int i = 0; i < total; i++) {
            JSONObject line = lines.optJSONObject(i);
            if (line == null) {
                continue;
            }
            boolean visible = line.has("text");
            revealed += visible ? 1 : 0;
            list.addView(lineView(line, visible));
        }
        Resources resources = getResources();
        int hidden = total - revealed;
        this.<TextView>findViewById(R.id.lines_summary)
                .setText(
                        getString(
                                R.string.lines_summary,
                                resources.getQuantityString(
                                        R.plurals.lines_summary_revealed, revealed, revealed),
                                resources.getQuantityString(
                                        R.plurals.lines_summary_private, hidden, hidden)));
    }

    /** Una posición: rótulo y, si está revelada, el texto tal como se firmó. */
    private View lineView(JSONObject line, boolean visible) {
        int position = line.optInt("position");
        LinearLayout item = new LinearLayout(this);
        item.setOrientation(LinearLayout.VERTICAL);
        item.setFocusable(true);
        int gap = Math.round(12 * getResources().getDisplayMetrics().density);
        item.setPadding(0, gap, 0, gap);
        TextView label = new TextView(this);
        label.setTextSize(14);
        label.setTypeface(Typeface.DEFAULT_BOLD);
        label.setText(
                visible
                        ? getString(R.string.line_revealed, position, line.optString("alias"))
                        : getString(R.string.line_private, position));
        item.addView(label);
        if (visible) {
            TextView text = new TextView(this);
            text.setTextSize(16);
            text.setTextIsSelectable(true);
            text.setText(line.optString("text"));
            item.addView(text);
        }
        return item;
    }

    // --- Cotejo -----------------------------------------------------------

    private void compare() {
        String reference =
                this.<EditText>findViewById(R.id.reference_input).getText().toString();
        if (reference.trim().isEmpty()) {
            return;
        }
        String message;
        try {
            JSONObject compared = new JSONObject(Core.compare(reference));
            switch (compared.optString("status")) {
                case "matched":
                    message = getString(R.string.compare_matched);
                    break;
                case "mismatch":
                    message = compared.optString("message");
                    break;
                default:
                    message = getString(R.string.compare_unavailable);
                    break;
            }
        } catch (JSONException e) {
            message = getString(R.string.compare_unavailable);
        }
        shownComparison = message;
        showComparison(message);
    }

    private void showComparison(String message) {
        TextView view = findViewById(R.id.compare_status);
        view.setText(message);
        view.setVisibility(message == null ? View.GONE : View.VISIBLE);
    }
}
