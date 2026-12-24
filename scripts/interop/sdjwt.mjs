// Instancia SD-JWT de la biblioteca TS (Identity Common), la misma para emitir y para leer.
import { createHash } from "node:crypto";
import { SdJwtInstance } from "@sd-jwt/core";

/**
 * Reclamaciones de un recibo tal como las resuelve la biblioteca TS, sin esquema.
 * @typedef {Record<string, unknown>} Claims
 */

/**
 * Instancia SD-JWT de la biblioteca TS sobre reclamaciones sin esquema.
 * @typedef {SdJwtInstance<Claims>} SdJwt
 */

/**
 * @param {import("@sd-jwt/core").SdJwtConfig} roles Funciones de firma o de verificación.
 * @returns {SdJwt}
 */
export const sdJwt = (roles) =>
  new SdJwtInstance({
    hashAlg: "sha-256",
    hasher: async (data, algorithm) =>
      new Uint8Array(
        createHash(algorithm.replace("-", ""))
          .update(typeof data === "string" ? data : new Uint8Array(data))
          .digest(),
      ),
    ...roles,
  });
