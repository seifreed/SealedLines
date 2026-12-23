// Cifras propias de la interfaz: ritmos de animación y de captura, y tamaños
// de trabajo del lienzo. Ninguna es un hecho del núcleo, y por eso están
// aquí y no en una pantalla: lo que una pantalla necesita saber del núcleo
// le llega en la proyección.

/** Milisegundos que cada código queda en pantalla antes de pasar al siguiente. */
export const FRAME_MS = 300;
/** Milisegundos entre dos imágenes de la cámara enviadas al lector. */
export const CAPTURE_MS = 120;
/** Lado mayor de la imagen reducida que la interfaz prefiere enviar. */
export const CAPTURE_SIDE = 800;
/** Píxeles que se convierten de una vez, para no desbordar la pila. */
export const CHUNK = 8192;
/** `HTMLMediaElement.HAVE_CURRENT_DATA`: ya hay una imagen que leer. */
export const HAVE_CURRENT_DATA = 2;
