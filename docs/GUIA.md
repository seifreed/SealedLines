# Guía de SealedLines

Versión de evaluación. Usa material ficticio hasta que el estado de candidatura indique qué plataformas y controles se han comprobado. No se afirma autenticidad de WhatsApp, veracidad, autoría, fechas reales ni validez judicial.

## Preparar una entrega

1. Elige **Preparar una entrega** y crea su almacén. Repite una frase larga y única; no tiene recuperación remota. Este almacén es independiente del visor.
2. Pulsa **Importar TXT**. Elige un TXT UTF-8 del perfil Android con guion o iOS con corchetes documentados en IMPORTADOR. Revisa cabeceras, líneas, participantes y advertencias. Busca localmente si lo necesitas. Puedes marcar un registro como evento o adjunto; una barrera nunca se salta para unir los mensajes a ambos lados.
3. Indica primer y último registro, incluidos. Revisa el tramo continuo (hasta 256 entradas) y confirma sus límites, alias y advertencias. El año se interpreta según el perfil; no acredita la fecha real. Si la interpretación es incorrecta, vuelve o cancela. No hay edición libre del cuerpo.
4. Escribe una etiqueta privada para el destinatario. Usa una etiqueta breve sin nombres reales. Ninguna posición está marcada de antemano. Elige explícitamente qué mensajes compartir y pulsa **Ver como destinatario**.
5. Revisa la salida y el acumulado. Los nombres, teléfonos y otros datos del cuerpo se mantienen. Si vas a revelar todo el tramo, confirma la advertencia específica. La vista caduca a los dos minutos.
6. Confirma y elige un archivo nuevo. Cancelar antes del compromiso no genera una entrega. Tras guardar, traslada el archivo por un canal privado y comprueba el destino. «Escrita localmente» no significa enviada ni recibida.

El TXT original no se modifica. No se guardan en el almacén el TXT completo, sus fechas, nombres de cabecera ni ruta. Al confirmar se conserva el tramo con alias y el material necesario para responder a futuras peticiones. El texto y el alias de una posición no autorizada no viajan en la entrega.

Para compartir el mismo tramo con otra persona, abre el expediente y elige **Compartir con otra persona**. Se exige una nueva etiqueta, selección y consentimiento. Se crea un expediente con otra clave, sales, emisor y recibo.

## Comprobar una entrega

1. Elige **Comprobar una entrega** y crea o abre su almacén independiente. Abre el archivo inicial. Primero aparece solo un resumen de recibo y posiciones. Los cuerpos se muestran después de verificar y guardar.
2. **Qué se ha comprobado** explica el alcance y muestra el identificador íntegro. La clave inicial viene de quien envió el archivo: hasta cotejar por otro canal solo se ha comprobado coherencia interna. Pega el identificador completo recibido por un medio de confianza y pulsa **Cotejar**. Una discrepancia bloquea nuevas peticiones y ampliaciones; no reemplaza la referencia. Un cotejo correcto permite continuar.
3. Cada hueco contiene únicamente su posición y **Mensaje privado**. **Pedir este mensaje** solicita solo ese hueco. **Pedir el anterior** solo procede para la posición contigua anterior si está privada. Revisa la confirmación y elige dónde guardar la petición.
4. Traslada la petición manualmente a la fuente. No contiene cuerpo, alias, motivo, contacto ni ruta. Se conserva localmente para cotejar la respuesta. Repetir su exportación conserva el identificador.
5. Abre la ampliación. Tiene que corresponder al recibo conservado y a una petición local pendiente. Solo tras verificarla se añade su posición. Un duplicado exacto no modifica el estado. Un error conserva los datos válidos anteriores.

**Cancelar petición** suspende su reexportación y la incorporación de una respuesta. **Reactivar petición** conserva el mismo identificador y requiere una acción explícita. Si has perdido el almacén y sus solicitudes sin poder recuperarlo, no importes una petición ajena como propia: hay que preparar otro expediente con consentimiento de la fuente.

## Responder a una petición

En el modo fuente, abre la petición. La aplicación busca su recibo y muestra la etiqueta privada prevista, el mensaje pedido, lo nuevo y el acumulado. La petición no acredita identidad: comprueba quién te la envió. Puedes **Denegar sin respuesta**, que registra la negativa solo en tu dispositivo, o autorizar exclusivamente esa posición. La última posición privada exige confirmación adicional. No se autoriza por una decisión anterior ni se crea otro recibo para ampliar el primero.

El visor no conoce automáticamente una negativa. No existen estados remotos de entrega, lectura o rechazo. Para recuperar una entrega perdida se reexporta la operación original; no se amplía de nuevo una posición ya autorizada.

## Intercambio sin archivos: códigos y cámara

Si los dos equipos están en la misma sala, puedes pasar la entrega, la petición o la ampliación de una pantalla a la cámara del otro equipo, sin memoria USB ni red. Es opcional: el intercambio por archivo sigue disponible en todos los pasos.

**Para enviar.** En la revisión previa a compartir, pulsa **Mostrar como códigos** en lugar de «Confirmar y elegir dónde guardar». Al pedir un mensaje, el botón **Mostrar como códigos** está en la confirmación. Se aplican las mismas revisiones y confirmaciones que con el archivo. La pantalla muestra uno o varios códigos que se repiten en bucle; déjalos visibles hasta que el otro equipo termine y pulsa **Retirar los códigos**. Si prefieres pasarlos uno a uno, marca **Avance manual, sin animación** y usa **Código anterior** y **Código siguiente**; con la reducción de movimiento activada en el sistema, el avance manual viene marcado.

**Para recibir.** Pulsa **Leer con la cámara** en la lista de expedientes o dentro del expediente. El sistema puede pedirte permiso para usar la cámara la primera vez. Apunta a la pantalla del otro equipo: verás «Tramas recibidas: 3 de 8» hasta completar la lectura. Después aparece el mismo resumen que al abrir un archivo, y nada se guarda hasta que lo confirmes. **Cancelar la lectura** cierra la cámara.

Qué conviene saber:

- La cámara solo se enciende mientras está abierta la pantalla «Leer con la cámara». Se cierra al terminar, al cancelar, al cambiar de pantalla, al bloquear y cuando la ventana pierde el foco. Las imágenes se analizan en este dispositivo y no se guardan.
- Quien vea o grabe la pantalla con los códigos obtiene lo mismo que con el archivo: lo que has autorizado y nada más. Comprueba quién tiene delante la pantalla.
- Mostrar los códigos no confirma que se hayan leído. La salida queda en **Salidas de este dispositivo** como «Pendiente de reintento» porque no se ha escrito ningún archivo; desde ahí puedes volver a mostrarla o guardarla.
- Caben salidas de hasta 48 KiB (256 códigos). Si una entrega es mayor, la aplicación lo indica antes de comprometer nada y hay que guardarla como archivo.
- Si no hay cámara, está ocupada o se deniega el permiso, la aplicación lo explica y ofrece abrir un archivo. En macOS el permiso se cambia en Ajustes del Sistema → Privacidad y seguridad → Cámara. En Linux la captura depende de los componentes multimedia de WebKitGTK instalados en el sistema.
- Si un código no es de SealedLines o pertenece a otro envío, se ignora con un aviso y la lectura continúa. Para empezar otro envío, cancela y vuelve a abrir el lector.

## Recuperación, bloqueo y eliminación

- **Salidas de este dispositivo** permite revisar y repetir los mismos bytes autorizados. Si la escritura fue incierta, se considera exposición potencial. Se vuelve a elegir destino; no se guardan rutas ni se sustituyen archivos existentes.
- **Bloquear**, **Salir del modo**, el cambio de modo, cinco minutos sin interacción o las notificaciones nativas de sesión/energía cierran el almacén y descartan borradores y vistas pendientes. Al perder foco se retira el contenido de la vista. Al volver se consulta el estado de Rust antes de descubrirla.
- En Linux hace falta systemd-logind y acceso a sus notificaciones locales por D-Bus. Si no está disponible el monitor de sesión, no se permite desbloquear. No se sustituye el cifrado ni el control de bloqueo por una opción insegura.
- **Eliminar expediente local** requiere confirmación. No elimina las copias de otras personas. Eliminar el expediente de fuente impide ampliarlo; el visor que conserva su copia puede seguir comprobándola.
- Si olvidas la frase, no se sobrescribe el almacén ni hay recuperación remota. Conserva el archivo anterior y sigue un procedimiento explícito de eliminación local o utiliza otra ubicación de datos del sistema.

El cifrado protege el almacén cerrado. No garantiza borrado físico, ausencia de capturas, limpieza de todas las copias de memoria del sistema ni revocación de archivos compartidos. Una copia antigua del almacén puede omitir autorizaciones posteriores que la aplicación no puede conocer.

## Accesibilidad y ejemplo

Hay foco visible, controles etiquetados y mensajes de estado. Los estados privados, autorizados y nuevos se expresan con texto. Usa Tab y Mayús+Tab para navegar, espacio para casillas y Escape para cancelar confirmaciones. Los botones de la cabecera controlan el zoom nativo. La disposición pasa a una columna en ventanas pequeñas y respeta reducción de movimiento. La auditoría automática no sustituye las pruebas con lectores de pantalla y participantes.

**Probar con una conversación ficticia** usa claves efímeras y el mismo verificador, exclusivamente en memoria. Revela 03, solicita 02 y permite autorizar o denegar. El 01 permanece privado. No se genera ningún archivo ni almacén. Salir del ejemplo descarta su estado.

En la cabecera, «Ampliar al 200 %» amplía la vista con el motor nativo. «Volver al 100 %» restablece el tamaño. Puedes recorrer estos botones con Tab y activarlos con Intro o espacio. Las columnas pasan a una sola cuando falta anchura y el contenido se puede desplazar.

En Linux, los selectores de archivo requieren xdg-desktop-portal y un proveedor FileChooser (por ejemplo xdg-desktop-portal-gtk), además del bus D-Bus de la sesión. El paquete Debian declara esos requisitos. Una sesión sin logind no permite abrir almacenes.

El resultado del cotejo y su formulario están siempre a la vista. «El identificador coincide con el que has introducido» solo confirma igualdad entre referencias; no acredita identidad humana. Si hay discrepancia, revisa el identificador antes de continuar.

En el ejemplo, denegar muestra una decisión local de la fuente y no crea respuesta. Tras autorizar 02, prueba «Comprobar una copia modificada» e «Intentar continuar con otro recibo»: el verificador conserva la referencia y la lectura válida. «Ver exactamente qué información conoce el destinatario» muestra solo sus archivos autorizados y su petición, no la emisión completa. «Volver a la lectura válida» devuelve el foco a los mensajes. Reiniciar genera otro expediente efímero.

El informe de exposición cuenta mensajes del tramo, compartidos o reservados y privados tras esta propuesta. El porcentaje se refiere a mensajes, no a caracteres ni anonimato. Fechas y nombres de cabecera no se exportan; los datos dentro del cuerpo se mantienen.
