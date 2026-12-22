export namespace Wire {
  export const VERSION = 2;

  export namespace Json {
    export class Codec {
      encode(value: unknown): string {
        return JSON.stringify({ version: VERSION, value });
      }

      decode(text: string): unknown {
        const message = JSON.parse(text);
        if (message.version !== VERSION) {
          throw new Error(`version ${message.version} is not supported`);
        }
        return message.value;
      }
    }

    export class Pretty {
      print(value: unknown): string {
        return JSON.stringify(value, null, 2);
      }
    }
  }

  export namespace Binary {
    export class Header {
      constructor(readonly length: number) {}

      write(target: Uint8Array): void {
        target[0] = this.length >> 8;
        target[1] = this.length & 255;
      }
    }

    export class Codec {
      encode(value: Uint8Array): Uint8Array {
        const out = new Uint8Array(value.length + 2);
        out[0] = value.length >> 8;
        out[1] = value.length & 255;
        out.set(value, 2);
        return out;
      }

      decode(bytes: Uint8Array): Uint8Array {
        const length = bytes[0] * 256 + bytes[1];
        return bytes.slice(2, length);
      }
    }
  }
}
