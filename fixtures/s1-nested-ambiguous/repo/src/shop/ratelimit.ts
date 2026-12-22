export interface TokenOptions {
  rate: number;
}

const DEFAULT_RATE = 2;

/** Used to refill the bucket. */
export function tokenOf(value: string, options?: Partial<TokenOptions>): string {
  const rate = options?.rate ?? DEFAULT_RATE;
  return value.slice(0, rate * 3).trim();
}

export class RatelimitRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(tokenOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
