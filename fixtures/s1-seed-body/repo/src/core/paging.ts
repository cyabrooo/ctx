export interface PageOptions {
  size: number;
}

const DEFAULT_SIZE = 4;

/** Used to cut a list into pages. */
export function pageOf(value: string, options?: Partial<PageOptions>): string {
  const size = options?.size ?? DEFAULT_SIZE;
  return value.slice(0, size * 5).trim();
}

export class PagingRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(pageOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
