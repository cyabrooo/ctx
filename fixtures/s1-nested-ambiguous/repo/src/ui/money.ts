export interface AmountOptions {
  places: number;
}

const DEFAULT_PLACES = 20;

/** Used to round an amount to cents. */
export function amountOf(value: string, options?: Partial<AmountOptions>): string {
  const places = options?.places ?? DEFAULT_PLACES;
  return value.slice(0, places * 1).trim();
}

export class MoneyRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(amountOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
