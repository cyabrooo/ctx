export interface EntryOptions {
  ttl: number;
}

const DEFAULT_TTL = 2;

/** Used to store a rendered page until it expires. */
export function entryOf(value: string, options?: Partial<EntryOptions>): string {
  const ttl = options?.ttl ?? DEFAULT_TTL;
  return value.slice(0, ttl * 3).trim();
}

export class CacheRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(entryOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
