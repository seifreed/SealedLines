# 0024 · La interfaz en siete idiomas

2026-12-23. La interfaz se ofrece en castellano, inglés, catalán, valenciano, euskera, gallego y aranés. La [decisión 0017](0017-pantallas-catalogo-y-formularios.md) dejó el catálogo preparado y solo el castellano activo. No cambia el contrato IPC, el núcleo Rust ni ningún formato.

## Motivo

El concurso valora que la herramienta sirva a quien la necesita en su lengua. Los seis idiomas estaban previstos en `LOCALES` y sin catálogo. Además, parte de lo que lee la persona no sale del catálogo: los avisos, los fallos y las advertencias los redacta el núcleo en castellano.

## Decisión

1. **Un catálogo completo por idioma** en `ui/src/i18n/<código>.ts`, por áreas en `ui/src/i18n/<código>/`, con los mismos archivos que `es/`. Los códigos son etiquetas BCP 47 válidas (`es`, `en`, `ca`, `ca-valencia`, `eu`, `gl`, `oc-aranes`) y sirven tal cual para `<html lang>` y para `Intl`.
2. **El compilador exige la forma de `es`.** Cada área se declara con su tipo (`Messages["app"]`…): si falta una entrada, sobra una o cambia la firma de una frase con datos, no compila. `CATALOGS` es un `Record<Locale, Messages>`, sin idiomas opcionales ni recurso silencioso al castellano.
3. **Plurales y enumeraciones con `Intl`, con reserva escrita.** `pluralFor` y `listFor` usan `Intl.PluralRules` e `Intl.ListFormat` del idioma. `Intl` no avisa cuando no trae datos de un idioma: aplica los del sistema. Node 26 y los motores web habituales no traen occitano, y el aranés saldría enumerado en inglés («02, 03, and 04»). Por eso ambas funciones comprueban antes `supportedLocalesOf` y, sin datos, usan una regla propia: singular solo para el uno (común a los siete idiomas) y la conjunción de cada idioma. Una prueba exige que la reserva dé lo mismo que `Intl` en los seis idiomas que sí tienen datos. `numbersFor` (decisión 0021) hace lo propio con las cifras: sin datos del idioma usa los del castellano, que comparte la coma decimal, y el separador de millares lo sigue fijando cada catálogo.
4. *(Sustituido por la [decisión 0026](0026-mensajes-por-clave.md): el núcleo envía claves y `i18n/core.ts` y su prueba ya no existen.)* **Los textos del núcleo se traducen en el catálogo, por su texto y no por su código.** `es/core.ts` repite, con una clave estable, cada frase que el núcleo y su adaptador redactan (avisos, fallos, advertencias del importador y el nombre de un recibo sin etiqueta). `i18n/core.ts` reconoce el texto que llega por su entrada en `es` y devuelve la del idioma activo; un hueco `{nombre}` casa con el dato que el núcleo intercala (una posición, un límite). Un texto sin entrada se enseña como llega.
   - No se traduce por `error_code`: un mismo código cubre varias frases (`UI_STATE` tiene una decena) y la [decisión 0019](0019-la-proyeccion-decide.md) prohíbe que la interfaz conozca los códigos del núcleo. El traductor no decide nada: solo cambia el texto que se pinta.
   - `core.test.ts` lee las fuentes Rust y falla si el núcleo redacta una frase sin entrada, o si el catálogo conserva una que el núcleo ya no usa. Los números de los límites son huecos, así que casan tanto escritos a mano como intercalados.
   - Solo se traducen los avisos, los fallos, las advertencias y, con su grupo propio, la etiqueta de un recibo sin nombre. Los cuerpos de los mensajes, los alias y las etiquetas que escribe la persona nunca pasan por el traductor de fallos.
5. **Selector en la cabecera.** Un `<select>` con etiqueta visible; cada opción lleva el nombre del idioma en ese idioma y su código en `lang`. El cambio es inmediato, no habla con el núcleo y conserva la pantalla y lo escrito. `I18nProvider` anota el idioma activo en `<html lang>`.
6. **Idioma inicial** según `navigator.languages`, en su orden: `ca-ES-valencia` y `ca-valencia` son valenciano, cualquier occitano es aranés, y si ninguno sirve rige el castellano.
7. **La elección no se guarda.** El almacenamiento web está prohibido en la interfaz y guardarla en el núcleo pide una acción nueva, un campo en la proyección y un archivo de preferencias sin cifrar anterior al desbloqueo: no es un cambio pequeño ni aditivo mientras se revisa el contrato IPC. La elección dura lo que la sesión; al abrir de nuevo rige el idioma del sistema.

## Alternativas

- Que el núcleo envíe claves en lugar de frases: es lo correcto a largo plazo y retiraría el cotejo por texto, pero cambia el contrato IPC, las doradas y las pruebas de diagnóstico. Quedó pendiente y lo hace la [decisión 0026](0026-mensajes-por-clave.md).
- Traducir por `error_code`: descartado, pierde la frase concreta y contradice la decisión 0019.
- Traducir en Rust: descartado, el núcleo necesitaría conocer el idioma de la interfaz y cada idioma nuevo obligaría a recompilarlo.
- Usar los datos de plural y lista del catalán para el aranés: los plurales coinciden, la conjunción no («i» frente a «e»).
- Una biblioteca de internacionalización: no hace falta para siete catálogos tipados; se evita una dependencia.

## Consecuencias

- **Las traducciones no las ha revisado ningún hablante nativo.** Son cuidadosas, con un glosario por idioma, pero las de euskera y aranés en particular necesitan revisión. La guía lo dice y pide correcciones.
- Un texto nuevo en el núcleo exige su entrada en los siete catálogos; la prueba lo recuerda. Mientras falte, se ve en castellano.
- Siguen en castellano: los nombres del filtro del diálogo nativo de archivos («Conversación exportada», «Archivo SealedLines»), el título de la ventana, los mensajes del registro de diagnóstico y la guía.
- Un fallo propio de la interfaz ya pintado (zoom, copia, bloqueo) también cambia de idioma, porque sus textos entran en el mismo cotejo.
- La regla de lint que deja nombrar los estados del núcleo en el catálogo se aplica a todos los idiomas (`ui/src/i18n/*/**`), y `decided.test.ts` excluye los catálogos de los siete.
- El valenciano es un catálogo propio con las formas de la AVL, no una copia del catalán; el aranés sigue la norma del Conselh Generau d'Aran.

## Glosario

| Castellano        | en            | ca                   | ca-valencia          | eu               | gl                | oc-aranes           |
| ----------------- | ------------- | -------------------- | -------------------- | ---------------- | ----------------- | ------------------- |
| expediente        | case file     | expedient            | expedient            | espediente       | expediente        | expedient           |
| recibo            | receipt       | rebut                | rebut                | hartu-agiri      | recibo            | recebut             |
| hueco             | gap           | buit                 | buit                 | hutsune          | oco               | uet                 |
| almacén           | vault         | magatzem             | magatzem             | biltegi          | almacén           | magasèm             |
| frase de acceso   | passphrase    | frase del magatzem   | frase del magatzem   | pasaesaldi       | frase do almacén  | frasa d'accès       |
| borrado de pánico | panic wipe    | esborrament de pànic | esborrament de pànic | izu-ezabaketa    | borrado de pánico | esfaçament de panic |
| frase de coacción | duress phrase | frase de coacció     | frase de coacció     | hertsapen-esaldi | frase de coacción | frasa de coaccion   |
| destinatario      | recipient     | destinatari          | destinatari          | hartzaile        | destinatario      | destinatari         |
| tramo             | range         | tram                 | tram                 | tarte            | tramo             | tram                |
| entrega           | delivery      | lliurament           | lliurament           | entrega          | entrega           | liurament           |
| ampliación        | extension     | ampliació            | ampliació            | zabalkuntza      | ampliación        | ampliacion          |
| cotejar           | compare       | acarar               | acarar               | erkatu           | cotexar           | comparar            |
| salida            | output        | sortida              | eixida               | irteera          | saída             | gessuda             |

El valenciano comparte el léxico técnico con el catalán y se distingue en lo demás: demostrativos (este, eixe), posesivos (teua, seua), incoativos en -ix (compartix, coincidix), subjuntivos en -a/-e (siga, haja), «guardar», «eixida», «arrere», «ací», «servici».

Dudas anotadas para quien revise: «hartu-agiri», «izu-ezabaketa» y «hertsapen-esaldi» son acuñaciones; «acarar» es correcto pero formal; en aranés, «tier» por «usar», los plurales en -i («còssi», «esbòssi») y el léxico técnico («plenatge», «hilat», «esbòs»); en todos los idiomas, los nombres de los menús de WhatsApp y Telegram están traducidos por sentido, sin contrastar con las aplicaciones.

## Pruebas

`npm run format`, `npm run lint`, `npm run build`, `npm test`. En `ui/src/i18n/`: `parity.test.ts` (mismas entradas, ningún texto vacío, coincidencias con el castellano solo en lista justificada, mismos huecos y marcas, datos de las frases), `plurals.test.tsx` (plurales y enumeraciones por idioma, reserva frente a `Intl`), `core.test.ts` (textos del núcleo frente a las fuentes Rust) y `components/LanguageSelect.test.tsx` (accesibilidad del selector, cambio en caliente, `<html lang>`, idioma inicial).
