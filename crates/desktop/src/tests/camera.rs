//! Cámara sintética: imágenes con códigos y su lectura trama a trama.
use super::*;

/// Imagen de cámara sintética con el código de una trama.
pub(super) fn frame_action(matrix: &Matrix) -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let (width, height, luma) = sealedlines_protocol::test_support::render(matrix, 4, 24).unwrap();
    Action::ScanFrame(ScanFrame {
        width,
        height,
        luma: BASE64_STANDARD.encode(luma),
    })
}
/// Imagen de cámara sintética con los códigos de dos tramas, uno al lado
/// del otro, como cuando la cámara ve dos pantallas a la vez.
pub(super) fn two_codes(left: &Matrix, right: &Matrix) -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let render = |matrix| sealedlines_protocol::test_support::render(matrix, 4, 24).unwrap();
    let ((left_width, left_height, left), (right_width, right_height, right)) =
        (render(left), render(right));
    let (width, height) = (left_width + right_width, left_height.max(right_height));
    let mut luma = vec![u8::MAX; width * height];
    for (row, line) in left.chunks(left_width).enumerate() {
        luma[row * width..row * width + left_width].copy_from_slice(line);
    }
    for (row, line) in right.chunks(right_width).enumerate() {
        let start = row * width + left_width;
        luma[start..start + right_width].copy_from_slice(line);
    }
    Action::ScanFrame(ScanFrame {
        width,
        height,
        luma: BASE64_STANDARD.encode(luma),
    })
}
pub(super) fn blank_frame() -> Action {
    use base64::{Engine, prelude::BASE64_STANDARD};
    Action::ScanFrame(ScanFrame {
        width: 64,
        height: 64,
        luma: BASE64_STANDARD.encode([200u8; 64 * 64]),
    })
}
/// Los códigos que la interfaz tiene en pantalla, de vuelta a módulos, como
/// los vería la cámara del otro equipo.
pub(super) fn frames_of(view: View, expected: OperationKind) -> Vec<Matrix> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    let Screen::Codes { kind, frames, .. } = view.screen else {
        panic!("Pantalla de códigos")
    };
    assert_eq!(kind, expected);
    let unpacked = |frame: CodeMatrix| {
        let packed = BASE64_STANDARD.decode(&frame.modules).unwrap();
        let dark = (0..frame.size * frame.size)
            .map(|index| packed[index / 8] & (0x80 >> (index % 8)) != 0)
            .collect();
        Matrix {
            size: frame.size,
            dark,
        }
    };
    frames.into_iter().map(unpacked).collect()
}
/// Enseña todas las tramas al lector, de la última a la primera.
pub(super) fn scan_all(desk: &mut Desk, frames: &[Matrix]) -> View {
    desk.run(Action::ScanStart {});
    let mut last = None;
    for (seen, matrix) in frames.iter().rev().enumerate() {
        let view = desk.run(frame_action(matrix));
        if seen + 1 < frames.len() {
            assert!(matches!(view.screen, Screen::Scan { received, total }
                    if received == seen + 1 && total == frames.len()));
        }
        last = Some(view);
    }
    last.unwrap()
}
