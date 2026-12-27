// Lo que las pruebas usan de jsdom, que no publica tipos propios.
declare module "jsdom" {
  export type DOMWindow = Window & typeof globalThis;
  /** Consola de la página: adónde van sus mensajes y los errores de su guion. */
  export class VirtualConsole {
    on(event: "jsdomError", listener: (error: Error) => void): this;
    forwardTo(console: Console): this;
  }
  export class JSDOM {
    constructor(
      html?: string,
      options?: {
        runScripts?: "dangerously";
        virtualConsole?: VirtualConsole;
        beforeParse?: (window: DOMWindow) => void;
      },
    );
    readonly window: DOMWindow;
  }
}
