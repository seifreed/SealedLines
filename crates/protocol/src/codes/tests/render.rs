//! El dibujo de una matriz que usan las pruebas de lectura con cámara de
//! este crate y de los que dependen de él: si se equivocara, esas pruebas
//! leerían otra imagen sin notarlo.
use super::*;
use crate::test_support::render;

const LIGHT: u8 = 235;
const DARK: u8 = 20;

/// Una matriz de dos módulos de lado, con escala 2 y margen 1: cada módulo
/// oscuro es un cuadrado de dos píxeles, desplazado por el margen.
#[test]
fn test_render_draws_each_dark_module_as_a_square_inside_the_margin() {
    let matrix = Matrix {
        size: 2,
        dark: vec![false, true, true, false],
    };
    let (width, height, luma) = render(&matrix, 2, 1).unwrap();
    assert_eq!((width, height), (6, 6));
    let (l, d) = (LIGHT, DARK);
    #[rustfmt::skip]
    let expected = [
        l, l, l, l, l, l,
        l, l, l, d, d, l,
        l, l, l, d, d, l,
        l, d, d, l, l, l,
        l, d, d, l, l, l,
        l, l, l, l, l, l,
    ];
    assert_eq!(luma, expected);
}

/// Con otra escala y otro margen el lado es `módulos * escala + 2 * margen`.
#[test]
fn test_render_side_is_the_modules_scaled_plus_both_margins() {
    let matrix = Matrix {
        size: 3,
        dark: vec![true; 9],
    };
    let (width, height, luma) = render(&matrix, 4, 5).unwrap();
    assert_eq!((width, height), (22, 22));
    assert_eq!(luma.len(), 22 * 22);
    assert_eq!(luma.iter().filter(|pixel| **pixel == DARK).count(), 12 * 12);
    // La esquina del dibujo, justo dentro del margen, y la de fuera.
    assert_eq!(luma[5 * 22 + 5], DARK);
    assert_eq!(luma[16 * 22 + 16], DARK);
    assert_eq!(luma[4 * 22 + 5], LIGHT);
    assert_eq!(luma[17 * 22 + 16], LIGHT);
}

#[test]
fn test_render_refuses_a_matrix_without_one_value_per_module() {
    let matrix = Matrix {
        size: 2,
        dark: vec![true; 3],
    };
    assert_eq!(render(&matrix, 2, 1), Err(CodeError::Image));
}
