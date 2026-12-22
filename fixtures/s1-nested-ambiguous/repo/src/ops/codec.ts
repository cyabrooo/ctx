export interface FrameOptions {
  size: number;
}

const DEFAULT_SIZE = 16;

/** Used to split a byte stream into frames. */
export function frameOf(value: string, options?: Partial<FrameOptions>): string {
  const size = options?.size ?? DEFAULT_SIZE;
  return value.slice(0, size * 2).trim();
}

export class CodecRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(frameOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
