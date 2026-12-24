//! Forma de una imagen de cámara admisible: lados suficientes, sin superar
//! el máximo de píxeles y con un byte por píxel. Cada caso incumple una
//! sola condición.
use super::*;

#[test]
fn image_at_the_smallest_side_and_at_the_most_pixels_is_admitted() {
    assert_eq!(check_image(32, 32, 32 * 32), Ok(()));
    assert_eq!(check_image(32, 64, 32 * 64), Ok(()));
    assert_eq!(check_image(64, 32, 64 * 32), Ok(()));
    assert_eq!(check_image(1000, 1000, MAX_PIXELS), Ok(()));
}

#[test]
fn image_too_narrow_too_low_too_large_or_of_another_length_is_refused() {
    for (width, height, length, case) in [
        (31, 64, 31 * 64, "estrecha"),
        (64, 31, 64 * 31, "baja"),
        (1001, 1000, 1001 * 1000, "un píxel de más por fila"),
        (64, 64, 64 * 64 - 1, "le falta un byte"),
        (64, 64, 64 * 64 + 1, "le sobra un byte"),
        (usize::MAX, 2, 64 * 64, "dimensiones que desbordan"),
    ] {
        assert_eq!(
            check_image(width, height, length),
            Err(CodeError::Image),
            "{case}"
        );
    }
}
