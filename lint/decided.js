// La proyección decide: formas con las que la interfaz repetía una regla, una
// cifra o un hecho del núcleo. Las aplica `eslint.config.js`.
//
// Estas reglas miran la sintaxis: avisan de un descuido, no demuestran nada, y
// quien quiera esquivarlas puede. La garantía está en los tipos, y lo que un
// tipo puede impedir ya no tiene regla aquí:
//   - los textos del núcleo no existen: llegan claves (`ipc/text.ts`), así que
//     no hay frase que buscar con `includes` ni que comparar;
//   - `error_code` y `stage` son `Unread` en `ipc/types.ts`: leerlos no compila;
//   - el catálogo no compila si le falta o le sobra una clave del núcleo, ni si
//     tiene lógica (`Catalog` solo admite textos y formas plurales).
// Lo que queda no se puede expresar con un tipo sin dejar de pintar: un
// estado hay que poder nombrarlo para darle su texto, y un atributo HTML o
// una comparación de longitudes son código válido. Motivo: decisiones 0019,
// 0021 y 0026 de docs/decisions/.

/** Atributos cuyo valor lee una persona o un lector de pantalla. */
export const TEXT_PROPS =
  "/^(aria-label|aria-description|placeholder|title|alt|label)$/";
/** Una cadena escrita en el código, con comillas o como plantilla. */
const STRING = ":matches(Literal[raw=/^[\"']/], TemplateLiteral)";

/** Archivos que escriben lo que dice el núcleo o reconocen sus rechazos. */
export const KEY_READERS = [
  "ui/src/screens/coreText.ts",
  "ui/src/ipc/dispatch.ts",
];
/**
 * La clave de un aviso o de un motivo sirve para elegir su texto, y eso se
 * hace en un solo sitio. Decidir qué se enseña o qué se puede hacer por la
 * clave sería volver a conocer los códigos del núcleo con otro nombre.
 */
export const MESSAGE_KEY = {
  selector: "MemberExpression[property.name='key']",
  message:
    "La clave de un mensaje del núcleo solo elige su texto, en screens/coreText.ts: para decidir, usa el campo de la proyección.",
};
export const CORE_STATE = {
  // Los estados del núcleo solo se nombran como tipo en `ipc/types.ts`.
  selector:
    ":not(TSLiteralType) > Literal[value=/^(pendiente|cotejado|discrepancia|satisfecha|cancelada)$/]",
  message:
    "El estado lo decide el núcleo: usa can_exchange, cancellable, reactivable o el campo de la proyección que corresponda.",
};
export const DECIDED = [
  CORE_STATE,
  MESSAGE_KEY,
  {
    selector:
      "JSXAttribute[name.name=/^(minLength|maxLength|min|max|step)$/] > Literal, JSXAttribute[name.name=/^(minLength|maxLength|min|max|step)$/] > JSXExpressionContainer > Literal",
    message:
      "Los límites del núcleo llegan en `limits` o en la proyección de la pantalla.",
  },
  {
    selector:
      "BinaryExpression[operator=/^[<>]=?$/][left.property.name='length'] > Literal.right[value>1]",
    message:
      "El tamaño de página es del núcleo: usa `has_next` o el campo que corresponda.",
  },
  {
    // Rangos de caracteres invisibles o de dirección: U+200B–200F, 202A–202E,
    // 2060–2069 y FEFF, escritos como escape o tal cual.
    selector:
      "Literal[raw=/\\\\u(200[b-f]|202[a-e]|206[0-9]|feff)|[\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/i]",
    message:
      "Qué carácter es invisible lo define el núcleo: el texto llega ya señalado en `marked`.",
  },
  {
    selector:
      "ObjectExpression > Property[key.name='kind'][value.value=/^(private|revealed)$/]",
    message:
      "La interfaz no fabrica líneas: lo que ve cada quien lo proyecta el núcleo.",
  },
];
/**
 * Una cifra con dos o más dígitos escrita en un texto: los límites y las
 * posiciones los envía el núcleo y el catálogo los interpola.
 */
export const CATALOG_FIGURE = [
  {
    selector: "Literal[raw=/[0-9]{2}/], TemplateElement[value.raw=/[0-9]{2}/]",
    message:
      "El catálogo no escribe cifras: las recibe como argumento y las interpola.",
  },
];
/**
 * Una constante numérica de módulo en una pantalla o en un componente puede
 * ser un hecho del núcleo afirmado por la interfaz. Las cifras que sí son de
 * la interfaz (ritmos de captura y de animación) están juntas y explicadas
 * en `ui/src/lib/figures.ts`: ninguna pantalla queda exenta.
 */
export const FIXED_FIGURE = {
  selector:
    "Program > :matches(VariableDeclaration, ExportNamedDeclaration > VariableDeclaration) > VariableDeclarator > Literal.init[raw=/^[0-9]/]",
  message:
    "Una cifra fija en una pantalla puede ser un hecho del núcleo: debe llegar en la proyección.",
};

/** Ningún texto visible se escribe en una pantalla o en un componente. */
export const CATALOG_TEXT = [
  {
    selector: `JSXAttribute[name.name=${TEXT_PROPS}] > Literal`,
    message: "Los textos visibles salen del catálogo ui/src/i18n/.",
  },
  {
    // `react/jsx-no-literals` no mira dentro de `a ? "x" : "y"` ni de `a && "x"`.
    selector: `:matches(JSXElement, JSXFragment) > JSXExpressionContainer :matches(ConditionalExpression, LogicalExpression) > ${STRING}`,
    message: "Los textos visibles salen del catálogo ui/src/i18n/.",
  },
];
