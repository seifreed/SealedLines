package org.sealedlines.verify;

/**
 * Texto de cada código que envía el núcleo. El núcleo no redacta: manda una
 * clave estable y los recursos de la aplicación la escriben en el idioma de la
 * persona. Un código desconocido tiene un texto genérico, nunca uno vacío.
 */
final class Texts {
    private Texts() {}

    /** Recurso del rechazo del verificador con ese código. */
    static int rejection(String code) {
        switch (code) {
            case "PROTO_FORMAT":
                return R.string.reject_proto_format;
            case "PROTO_VERSION":
                return R.string.reject_proto_version;
            case "PROTO_LIMIT":
                return R.string.reject_proto_limit;
            case "PROTO_PROFILE":
                return R.string.reject_proto_profile;
            case "PROTO_DRAFT":
                return R.string.reject_proto_draft;
            case "PROTO_INTERNAL":
                return R.string.reject_proto_internal;
            case "PROTO_SIGNATURE":
                return R.string.reject_proto_signature;
            case "PROTO_UNKNOWN_RECEIPT":
                return R.string.reject_proto_unknown_receipt;
            case "PROTO_RECEIPT_CONFLICT":
                return R.string.reject_proto_receipt_conflict;
            case "PROTO_COMPARE_MISMATCH":
                return R.string.reject_proto_compare_mismatch;
            case "PROTO_REQUEST_MISMATCH":
                return R.string.reject_proto_request_mismatch;
            case "PROTO_ALREADY_EXPOSED":
                return R.string.reject_proto_already_exposed;
            case "PROTO_STALE_PREVIEW":
                return R.string.reject_proto_stale_preview;
            case "PROTO_CONSENT_REQUIRED":
                return R.string.reject_proto_consent_required;
            case "PROTO_FILLER":
                return R.string.reject_proto_filler;
            case Report.INTERNAL:
                return R.string.reject_mobile_internal;
            case Report.UNREADABLE:
                return R.string.reject_mobile_unreadable;
            default:
                return R.string.reject_unknown;
        }
    }

    /** Recurso del aviso del lector de códigos con ese código. */
    static int notice(String code) {
        switch (code) {
            case "QR_EMPTY":
                return R.string.notice_qr_empty;
            case "QR_TOO_LARGE":
                return R.string.notice_qr_too_large;
            case "QR_FRAME":
                return R.string.notice_qr_frame;
            case "QR_VERSION":
                return R.string.notice_qr_version;
            case "QR_FOREIGN":
                return R.string.notice_qr_foreign;
            case "QR_DIGEST":
                return R.string.notice_qr_digest;
            case "QR_IMAGE":
                return R.string.notice_qr_image;
            default:
                return R.string.notice_unknown;
        }
    }

    /** Recurso que explica un archivo que no es una entrega inicial. */
    static int unsupported(String kind) {
        switch (kind) {
            case "grant":
                return R.string.unsupported_grant;
            case "request":
                return R.string.unsupported_request;
            default:
                return R.string.unsupported_other;
        }
    }

    /** Recurso del resultado de un cotejo; 0 si todavía no se ha cotejado. */
    static int comparison(Comparison comparison) {
        switch (comparison.status) {
            case MATCHED:
                return R.string.compare_matched;
            case MISMATCH:
            case FAILED:
                return rejection(comparison.code);
            case UNAVAILABLE:
                return R.string.compare_unavailable;
            default:
                return 0;
        }
    }

    /** Recurso del aviso de la pantalla de inicio; 0 si no hay aviso. */
    static int home(ViewState.Notice notice) {
        switch (notice) {
            case WORKING:
                return R.string.working;
            case FILE_UNREADABLE:
                return R.string.file_unreadable;
            case CAMERA_DENIED:
                return R.string.camera_denied;
            case CAMERA_UNAVAILABLE:
                return R.string.camera_unavailable;
            default:
                return 0;
        }
    }
}
