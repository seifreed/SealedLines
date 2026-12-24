package org.sealedlines.verify;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.Build;
import android.os.PersistableBundle;
import android.text.Selection;
import android.text.Spannable;
import android.util.AttributeSet;
import android.widget.TextView;

/**
 * Texto revelado de un recibo, seleccionable. Lo que se copia de él va al
 * portapapeles marcado como sensible, para que el sistema no lo enseñe en la
 * vista previa del portapapeles ni en sus sugerencias. «Copiar» llega aquí
 * desde la barra de selección, el teclado y la accesibilidad.
 */
public final class SensitiveTextView extends TextView {
    /**
     * Marca de contenido sensible. La constante existe desde Android 13; antes
     * se escribe la misma clave, que es la que la plataforma documenta para
     * las versiones anteriores.
     */
    static final String SENSITIVE =
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                    ? ClipDescription.EXTRA_IS_SENSITIVE
                    : "android.content.extra.IS_SENSITIVE";

    public SensitiveTextView(Context context, AttributeSet attributes) {
        super(context, attributes);
    }

    @Override
    public boolean onTextContextMenuItem(int id) {
        if (id != android.R.id.copy) {
            return super.onTextContextMenuItem(id);
        }
        CharSequence text = getText();
        int start = Math.max(0, Math.min(getSelectionStart(), getSelectionEnd()));
        int end = Math.max(0, Math.max(getSelectionStart(), getSelectionEnd()));
        if (start == end) {
            return true;
        }
        // Solo el texto, sin el resaltado de los códigos.
        ClipData clip = ClipData.newPlainText(null, text.subSequence(start, end).toString());
        PersistableBundle extras = new PersistableBundle();
        extras.putBoolean(SENSITIVE, true);
        clip.getDescription().setExtras(extras);
        getContext().getSystemService(ClipboardManager.class).setPrimaryClip(clip);
        if (text instanceof Spannable) {
            // Sin selección, la plataforma cierra su barra, como al copiar.
            Selection.setSelection((Spannable) text, end);
        }
        return true;
    }
}
