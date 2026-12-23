# 0009 · Verificación independiente y paquetes de evaluación

Fecha: 2026-12-21. Estado: implementación local; distribución pendiente.

## Decisión y alternativas

Se mantiene una entrada de empaquetado pequeña en Node que llama a la CLI Tauri instalada, con `--locked`, fecha del commit, zona UTC y remapeo de rutas Rust. Genera un informe local sin firma. Un segundo comando construye dos clones sin compartir salidas y compara ejecutable y web. Se evita añadir una plataforma de publicación o credenciales: el usuario autorizó commits y pushes, no publicar el producto.

El inventario CycloneDX distingue construcción, desarrollo y ejecución para el destino consultado. Recoge textos de paquetes, fuentes nativas SQLCipher/OpenSSL y avisos complementarios de las revisiones públicas identificadas por Cargo. Comprueba las huellas de esos avisos y enumera faltantes. No confunde un texto LICENSE.md con una revisión jurídica final de derivados de SDK. Los paquetes incluyen inventario y avisos; las fuentes, tipografía del sistema e iconos propios se describen en la guía de compilación.

La verificación independiente se amplía de Rust → TypeScript a ida y vuelta usando las bibliotecas JOSE/SD-JWT mantenidas y claves efímeras. El ensayo conserva el recibo literal, requiere petición correspondiente y comprueba la selección exacta. Los vectores de lectura originales permanecen intactos.

## Pruebas y consecuencias

La prueba de corte termina procesos propios antes y después de confirmar una transacción SQLCipher y comprueba recuperación, integridad y ausencia de un marcador sintético en base y diario. `SQLITE_FULL` se provoca con el límite de páginas; no se afirma haber llenado un volumen físico ni simulado una pérdida eléctrica durante fsync.

La compilación Linux detectó un import condicionado incorrectamente; se corrige sin relajar Clippy. La vigilancia de energía en macOS/Windows también bloquea si deja de leer. Windows-sys pasa a 0.101.0 tras contrastar el registro y las notas de Microsoft (Rust mínimo 1.85, compatible con 1.100.1). La ejecución nativa Windows continúa pendiente.

Los primeros jobs de GitHub no iniciaron pasos: la cuenta requiere resolver pagos o límite de gasto. Se conserva ese bloqueo y se usa un contenedor Linux local para la cobertura disponible. No se modifica la facturación. Las diferencias de versiones nativas de la decisión 0005, las licencias pendientes y los ensayos externos siguen bloqueando una recomendación de distribución.

La verificación técnica macOS descubrió que la firma del enlazador no sellaba recursos de la app. Se fija la identidad ad hoc `-` admitida por Tauri, se incluyen los iconos y se ejecuta codesign --verify --deep --strict antes de emitir el informe de paquete. No se usa un certificado ni una cuenta Apple, ni se afirma notarización. El ensayo nativo pudo repetirse tras el nuevo paquete.


## Cierre local de 2026-12-22

Las reconstrucciones de `8619ed3` coinciden en ejecutable y web tanto en macOS ARM64 como en Ubuntu 26.04 ARM64 local. Se conservan informes sin rutas privadas en docs/evidence y se describe el alcance en REPRODUCIBILITY.md. No se amplía esa conclusión a instaladores ni SDK distintos.

La matriz Linux de CI usa Ubuntu 24.04 x64 para comprobar el mínimo previsto y construir sobre esa base de bibliotecas. El contenedor Ubuntu 26.04 ARM64 complementa esa cobertura. Se descarta ignorar el aviso de etiqueta desconocida de actionlint para Ubuntu 26.04: el destino mínimo es una comprobación útil y la receta pasa el validador sin exclusiones. La ejecución manual añade las dos reconstrucciones y conserva solo informes, avisos y vectores sintéticos; no publica instaladores ni incorpora permisos de escritura al repositorio. La facturación sigue impidiendo resultados remotos.
