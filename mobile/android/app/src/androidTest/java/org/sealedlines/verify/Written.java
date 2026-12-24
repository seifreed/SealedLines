package org.sealedlines.verify;

import android.text.Editable;
import android.text.TextWatcher;

/** Cuenta las veces que se escribe en un rótulo: cada una se anunciaría. */
final class Written implements TextWatcher {
    private final int[] count;

    Written(int[] count) {
        this.count = count;
    }

    @Override
    public void beforeTextChanged(CharSequence text, int start, int before, int after) {}

    @Override
    public void onTextChanged(CharSequence text, int start, int before, int count) {}

    @Override
    public void afterTextChanged(Editable text) {
        count[0]++;
    }
}
