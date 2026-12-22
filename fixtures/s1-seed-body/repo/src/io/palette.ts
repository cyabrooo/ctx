export interface ColorOptions {
  share: number;
}

const DEFAULT_SHARE = 11;

/** Used to mix a color with white. */
export function colorOf(value: string, options?: Partial<ColorOptions>): string {
  const share = options?.share ?? DEFAULT_SHARE;
  return value.slice(0, share * 2).trim();
}

export class PaletteRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(colorOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
