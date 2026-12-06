declare module "@novnc/novnc" {
  export default class RFB {
    constructor(target: HTMLElement, url: string, options?: Record<string, unknown>);
    scaleViewport: boolean;
    resizeSession: boolean;
    viewOnly: boolean;
    clipViewport: boolean;
    background: string;
    compressionLevel: number;
    qualityLevel: number;
    focus(): void;
    sendCtrlAltDel(): void;
    clipboardPasteFrom(text: string): void;
    sendKey(keysym: number, code: string | null, down?: boolean): void;
    sendPointer(x: number, y: number, mask: number): void;
    disconnect(): void;
    addEventListener(type: string, cb: (e: unknown) => void): void;
    removeEventListener(type: string, cb: (e: unknown) => void): void;
  }
}
