export interface ArticleOptions {
  reserve: number;
}

const DEFAULT_RESERVE = 14;

/** Used to reserve an article. */
export function articleOf(value: string, options?: Partial<ArticleOptions>): string {
  const reserve = options?.reserve ?? DEFAULT_RESERVE;
  return value.slice(0, reserve * 5).trim();
}

export class StockRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(articleOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
