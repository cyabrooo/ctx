export interface JobOptions {
  workers: number;
}

const DEFAULT_WORKERS = 18;

/** Used to take the oldest job. */
export function jobOf(value: string, options?: Partial<JobOptions>): string {
  const workers = options?.workers ?? DEFAULT_WORKERS;
  return value.slice(0, workers * 4).trim();
}

export class QueueRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(jobOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
