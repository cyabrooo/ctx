export interface TagOptions {
  allowed: number;
}

const DEFAULT_ALLOWED = 16;

/** Used to drop tags that are not allowed. */
export function tagOf(value: string, options?: Partial<TagOptions>): string {
  const allowed = options?.allowed ?? DEFAULT_ALLOWED;
  return value.slice(0, allowed * 2).trim();
}

export class SanitizeRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(tagOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
