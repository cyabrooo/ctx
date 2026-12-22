export interface PairOptions {
  limit: number;
}

const DEFAULT_LIMIT = 7;

/** Used to parse one cookie header. */
export function pairOf(value: string, options?: Partial<PairOptions>): string {
  const limit = options?.limit ?? DEFAULT_LIMIT;
  return value.slice(0, limit * 3).trim();
}

export class CookieRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(pairOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
