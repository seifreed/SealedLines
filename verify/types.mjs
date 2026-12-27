// Tipos de datos del verificador. Describen valores que ya han pasado su contrato de `schemas/`;
// este módulo no contiene código.

/**
 * Versión del formato de intercambio.
 * @typedef {1 | 2} FormatVersion
 */

/**
 * Clave pública P-256 del sobre inicial, como JWK.
 * @typedef {object} PublicJwk
 * @property {"EC"} kty
 * @property {"P-256"} crv
 * @property {string} x
 * @property {string} y
 */

/**
 * Sobre con la primera entrega y la clave que verifica toda la cadena.
 * @typedef {object} InitialEnvelope
 * @property {FormatVersion} v
 * @property {"initial"} kind
 * @property {PublicJwk} key
 * @property {string} delivery JWS compacta de la entrega.
 */

/**
 * Sobre con una ampliación firmada con la clave del sobre inicial.
 * @typedef {object} GrantEnvelope
 * @property {FormatVersion} v
 * @property {"grant"} kind
 * @property {string} delivery JWS compacta de la entrega.
 */

/**
 * Sobre sin firma que pide revelar una posición de un recibo. Solo existe en la versión 1.
 * @typedef {object} RequestEnvelope
 * @property {1} v
 * @property {"request"} kind
 * @property {string} receiptId
 * @property {string} requestId
 * @property {number} slot
 */

/**
 * @typedef {InitialEnvelope | GrantEnvelope} DeliveryEnvelope
 * @typedef {DeliveryEnvelope | RequestEnvelope} Envelope
 */

/**
 * Contenido firmado de una entrega (firma exterior).
 * @typedef {object} Delivery
 * @property {FormatVersion} v
 * @property {"initial" | "grant"} kind
 * @property {string} receiptId Resumen SHA-256 del recibo, en base64url.
 * @property {number[]} slots Posiciones que la entrega declara revelar.
 * @property {string} presentation Presentación SD-JWT: recibo y revelaciones separados por `~`.
 * @property {string} [requestId] Petición a la que responde una ampliación.
 */

/**
 * Cabecera protegida de una JWS: algoritmo y tipo del contenido firmado.
 * @typedef {object} ProtectedHeader
 * @property {"ES256"} alg
 * @property {"sealedlines+sd-jwt" | "sealedlines-delivery+jwt"} typ
 */

/**
 * Nombre de la declaración de una posición del recibo: `m001` … `m256`.
 * @typedef {`m${string}`} PositionName
 */

/**
 * Posición del recibo: el resumen de su única revelación posible.
 * @typedef {object} ReceiptSlot
 * @property {[digest: string]} _sd
 */

/**
 * Contenido firmado del recibo (firma interior). Además de los campos fijos lleva una
 * declaración `m001` … por posición.
 * @typedef {{ v: FormatVersion, iss: string, n: number, _sd_alg: "sha-256" } & { [name: PositionName]: ReceiptSlot }} Receipt
 */

/**
 * Mensaje que hace visible una revelación.
 * @typedef {object} Message
 * @property {string} alias
 * @property {string} text
 */

/**
 * Revelación descodificada: sal, nombre de la posición y mensaje.
 * @typedef {[salt: string, name: PositionName, message: Message]} Disclosure
 */

/**
 * Tipo del valor que cumple el contrato de cada clase de documento.
 * @typedef {object} Documents
 * @property {Envelope} envelope
 * @property {ProtectedHeader} header
 * @property {Delivery} delivery
 * @property {Receipt} receipt
 * @property {Disclosure} disclosure
 */

/**
 * Posición que la cadena no revela: un mensaje no entregado o, en el formato 2, relleno.
 * @typedef {object} PrivateLine
 * @property {"private"} kind
 * @property {number} position
 */

/**
 * Posición revelada, con su mensaje.
 * @typedef {object} RevealedLine
 * @property {"revealed"} kind
 * @property {number} position
 * @property {string} alias
 * @property {string} text
 */

/** @typedef {PrivateLine | RevealedLine} Line */

/**
 * Entrega comprobada: firmas, perfil del recibo, revelaciones y posiciones.
 * @typedef {object} VerifiedDelivery
 * @property {string} receiptId
 * @property {string} receipt JWS compacta del recibo, tal como viaja en la presentación.
 * @property {Line[]} lines
 * @property {Delivery} outer
 * @property {FormatVersion} version
 */

/**
 * Cotejo de la referencia del recibo con la recibida por otro canal: `pending` si no se aportó
 * ninguna, `matched` si se aportó y coincide. Una que no coincide no da resultado: es un rechazo.
 * @typedef {"pending" | "matched"} Comparison
 */

/**
 * Resultado de `verifyChain`.
 * @typedef {object} ChainResult
 * @property {FormatVersion} format
 * @property {string} receipt_id
 * @property {Comparison} comparison
 * @property {Line[]} lines
 */

export {};
