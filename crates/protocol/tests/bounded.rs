//! Lo que se reserva para rechazar un JWS compacto no crece con lo que trae.
//! Un texto hecho solo de separadores cabe en el límite de una entrega y no
//! tiene tres segmentos: se rechaza tras mirar los cuatro primeros trozos,
//! sin guardar uno por cada separador. Se cuentan bytes reservados, no
//! tiempo, con un asignador que solo suma.
//!
//! Esta prueba va sola en su binario: el contador es de todo el proceso.
use sealedlines_protocol::{DELIVERY_LIMIT, Error, test_support::read_compact};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Bytes pedidos al asignador desde que arrancó el proceso.
static REQUESTED: AtomicUsize = AtomicUsize::new(0);

/// El asignador del sistema, contando lo que se le pide.
struct Counting;

// SAFETY: todas las operaciones las hace `System`, con los mismos argumentos
// que recibe; aquí solo se suma el tamaño pedido a un contador atómico.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        REQUESTED.fetch_add(layout.size(), Relaxed);
        // SAFETY: `layout` es el que recibió esta llamada, sin tocar.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` lo entregó `System` con ese mismo `layout`.
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        REQUESTED.fetch_add(size, Relaxed);
        // SAFETY: `pointer` lo entregó `System` con ese mismo `layout`.
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Lo más que puede reservar el rechazo de un compacto por sus segmentos:
/// los cuatro trozos que mira y el registro del rechazo, con mucho margen.
/// Un trozo por separador serían dieciséis bytes por cada byte del texto.
const BOUND: usize = 16 * 1024;

#[test]
fn rejecting_a_compact_made_of_separators_reserves_a_bounded_amount() {
    for size in [4, 1 << 20, DELIVERY_LIMIT] {
        let compact = ".".repeat(size);
        let before = REQUESTED.load(Relaxed);
        let result = read_compact(&compact).map(|_| ());
        let requested = REQUESTED.load(Relaxed) - before;
        assert_eq!(result, Err(Error::Format), "{size}");
        assert!(requested < BOUND, "{size}: {requested} bytes reservados");
    }
}
