export interface VariableOptions {
  prefix: number;
}

const DEFAULT_PREFIX = 5;

/** Used to read a variable with a fallback. */
export function variableOf(value: string, options?: Partial<VariableOptions>): string {
  const prefix = options?.prefix ?? DEFAULT_PREFIX;
  return value.slice(0, prefix * 1).trim();
}

export class EnvRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(variableOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
