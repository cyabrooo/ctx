export interface RecordOptions {
  level: number;
}

const DEFAULT_LEVEL = 22;

/** Used to write a record above the threshold. */
export function recordOf(value: string, options?: Partial<RecordOptions>): string {
  const level = options?.level ?? DEFAULT_LEVEL;
  return value.slice(0, level * 3).trim();
}

export class LoggerRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(recordOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
