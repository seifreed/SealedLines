package org.sealedlines.verify;

import android.util.Log;

/** Eventos móviles cerrados: nunca recibe datos del archivo ni una excepción. */
final class NativeDiagnostics {
    enum Event {
        DOCUMENT_READ_FAILED,
        READ_QUEUE_REJECTED,
        CORE_FILE_FAILED,
        CORE_FRAME_FAILED,
        CORE_COMPARISON_FAILED,
        CAMERA_UNAVAILABLE
    }

    private static final String TAG = "SealedLinesVerify";

    private NativeDiagnostics() {}

    static void record(Event event) {
        switch (event) {
            case CORE_FILE_FAILED:
            case CORE_FRAME_FAILED:
            case CORE_COMPARISON_FAILED:
                Log.e(TAG, event.name());
                break;
            default:
                Log.w(TAG, event.name());
        }
    }
}
