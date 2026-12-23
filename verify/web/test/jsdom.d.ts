// Lo que las pruebas usan de jsdom, que no publica tipos propios.
declare module "jsdom" {
  export type DOMWindow = Window & typeof globalThis;
  export class JSDOM {
    constructor(
      html?: string,
      options?: {
        runScripts?: "dangerously";
        beforeParse?: (window: DOMWindow) => void;
      },
    );
    readonly window: DOMWindow;
  }
}
