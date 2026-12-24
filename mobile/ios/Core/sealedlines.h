/*
 * Núcleo de «SealedLines Verify» para iOS (módulo SealedLinesCore).
 *
 * Abre una entrega inicial desde un archivo o desde códigos QR leídos con la
 * cámara y responde con el veredicto del verificador. No guarda nada, no toca
 * el disco ni la red y no emite ni firma: solo lee.
 *
 * Cada respuesta `char *` es JSON en UTF-8 terminado en NUL, el mismo que
 * recibe la aplicación de Android. Nunca es NULL y pasa a ser de quien llama,
 * que la libera con `sealedlines_string_free` y con nada más. Un puntero nulo
 * con longitud, un texto que no es UTF-8 o un fallo interno se responden con
 * {"status":"rejected","code":"MOBILE_INTERNAL"}. Los punteros de entrada
 * pueden ser NULL si su longitud es 0, y solo se leen durante la llamada.
 *
 * Hay una sesión por proceso; las llamadas se pueden hacer desde cualquier
 * hilo y se atienden de una en una.
 *
 * `crates/ios` implementa estas funciones; su prueba
 * `header_declares_exactly_what_is_exported` falla si esta cabecera y lo que
 * exporta dejan de coincidir.
 */
#ifndef SEALEDLINES_H
#define SEALEDLINES_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Bytes que se leen de un archivo como máximo: uno más que el límite del
 * formato, para que el exceso lo rechace el núcleo. */
int64_t sealedlines_file_limit(void);

/* Píxeles (ancho por alto) que admite el lector en una imagen de cámara. */
int64_t sealedlines_pixel_limit(void);

/* Veredicto de un archivo de intercambio. Olvida el recibo anterior. */
char *sealedlines_open_file(const uint8_t *bytes, size_t length);

/* Incorpora los códigos de una imagen de luminancia (un byte por píxel, por
 * filas, sin relleno; `length` = `width` * `height`) y devuelve el progreso
 * de la lectura o, con el envío completo, el veredicto. */
char *sealedlines_scan_frame(uint32_t width, uint32_t height, const uint8_t *luma, size_t length);

/* Coteja la referencia dictada por la fuente (UTF-8, sin NUL final) con la
 * del recibo comprobado. */
char *sealedlines_compare(const uint8_t *text_utf8, size_t length);

/* Olvida el recibo comprobado y la lectura en curso. */
void sealedlines_reset(void);

/* Libera una respuesta de este núcleo. NULL no hace nada. */
void sealedlines_string_free(char *answer);

#ifdef __cplusplus
}
#endif

#endif /* SEALEDLINES_H */
