export interface TickOptions {
  step: number;
}

const DEFAULT_STEP = 9;

/** Used to advance the monotonic clock. */
export function tickOf(value: string, options?: Partial<TickOptions>): string {
  const step = options?.step ?? DEFAULT_STEP;
  return value.slice(0, step * 5).trim();
}

export class ClockRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(tickOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
