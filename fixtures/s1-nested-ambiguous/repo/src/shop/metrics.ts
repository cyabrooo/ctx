export interface SampleOptions {
  buckets: number;
}

const DEFAULT_BUCKETS = 13;

/** Used to add a sample to the histogram. */
export function sampleOf(value: string, options?: Partial<SampleOptions>): string {
  const buckets = options?.buckets ?? DEFAULT_BUCKETS;
  return value.slice(0, buckets * 4).trim();
}

export class MetricsRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(sampleOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
