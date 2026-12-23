// La proyección decide: las formas con las que la interfaz repetía una regla,
// una cifra o un hecho del núcleo, para que no vuelvan. Las aplica
// `eslint.config.js`. Motivo: docs/decisions/0019 y 0021.

/** Atributos cuyo valor lee una persona o un lector de pantalla. */
export const TEXT_PROPS =
  "/^(aria-label|aria-description|placeholder|title|alt|label)$/";
/** Una cadena escrita en el código, con comillas o como plantilla. */
const STRING = ":matches(Literal[raw=/^[\"']/], TemplateLiteral)";

/**
 * La proyección decide (docs/decisions/0019-la-proyeccion-decide.md): la
 * interfaz no repite reglas del núcleo. Estas formas son las que tenían las
 * once reglas retiradas de `ui/src/lib/rules.ts`, más las de la decisión 0021:
 * rangos de caracteres invisibles, líneas fabricadas, límites en HTML y el
 * número de la etapa del ejemplo.
 */
export const CORE_STATE = {
  // Los estados del núcleo solo se nombran como tipo en `ipc/types.ts`.
  selector:
    ":not(TSLiteralType) > Literal[value=/^(pendiente|cotejado|discrepancia|satisfecha|cancelada)$/]",
  message:
    "El estado lo decide el núcleo: usa can_exchange, cancellable, reactivable o el campo de la proyección que corresponda.",
};
export const DECIDED = [
  CORE_STATE,
  {
    selector: `CallExpression[callee.property.name=/^(includes|startsWith|endsWith|indexOf|search|match)$/] > ${STRING}.arguments`,
    message:
      "No se decide por el texto de un mensaje del núcleo: usa el campo de la proyección.",
  },
  {
    selector:
      ":not(TSLiteralType) > Literal[value=/^[A-Z][A-Z0-9]*(_[A-Z0-9]+)+$/]",
    message:
      "La interfaz no conoce los códigos de fallo del núcleo: la ayuda llega en `help`.",
  },
  {
    selector: "MemberExpression[property.name='error_code']",
    message:
      "El código del fallo es para el diagnóstico: la interfaz usa `error` y `help`.",
  },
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
  {
    selector: "MemberExpression[property.name='stage']",
    message:
      "El número de la etapa es del núcleo: la interfaz se guía por `phase`.",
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
 * ser un hecho del núcleo afirmado por la interfaz. Las de estos archivos son
 * de la propia interfaz: ritmos de captura y de animación.
 */
export const OWN_FIGURES = [
  "ui/src/screens/scan/ScanScreen.tsx",
  "ui/src/screens/scan/luma.ts",
  "ui/src/screens/codes/CodesScreen.tsx",
];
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
