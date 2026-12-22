export interface VisitorOptions {
  days: number;
}

const DEFAULT_DAYS = 23;

/** Used to remember a visitor. */
export function visitorOf(value: string, options?: Partial<VisitorOptions>): string {
  const days = options?.days ?? DEFAULT_DAYS;
  return value.slice(0, days * 4).trim();
}

export class SessionRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(visitorOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
