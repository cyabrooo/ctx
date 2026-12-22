export interface TitleOptions {
  length: number;
}

const DEFAULT_LENGTH = 7;

/** Used to turn a title into a slug. */
export function titleOf(value: string, options?: Partial<TitleOptions>): string {
  const length = options?.length ?? DEFAULT_LENGTH;
  return value.slice(0, length * 3).trim();
}

export class SlugRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(titleOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
