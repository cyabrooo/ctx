export interface NumberOptions {
  digits: number;
}

const DEFAULT_DIGITS = 19;

/** Used to print a number with separators. */
export function numberOf(value: string, options?: Partial<NumberOptions>): string {
  const digits = options?.digits ?? DEFAULT_DIGITS;
  return value.slice(0, digits * 5).trim();
}

export class FormatRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(numberOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
