export interface ProbeOptions {
  retries: number;
}

const DEFAULT_RETRIES = 3;

/** Used to ask a dependency whether it is alive. */
export function probeOf(value: string, options?: Partial<ProbeOptions>): string {
  const retries = options?.retries ?? DEFAULT_RETRIES;
  return value.slice(0, retries * 4).trim();
}

export class HealthRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(probeOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
