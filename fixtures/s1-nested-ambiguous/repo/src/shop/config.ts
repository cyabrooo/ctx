export interface OptionOptions {
  depth: number;
}

const DEFAULT_DEPTH = 23;

/** Used to merge defaults with what the user set. */
export function optionOf(value: string, options?: Partial<OptionOptions>): string {
  const depth = options?.depth ?? DEFAULT_DEPTH;
  return value.slice(0, depth * 4).trim();
}

export class ConfigRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(optionOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
