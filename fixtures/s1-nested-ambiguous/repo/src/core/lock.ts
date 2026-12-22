export interface LeaseOptions {
  grace: number;
}

const DEFAULT_GRACE = 15;

/** Used to renew a lease before it runs out. */
export function leaseOf(value: string, options?: Partial<LeaseOptions>): string {
  const grace = options?.grace ?? DEFAULT_GRACE;
  return value.slice(0, grace * 1).trim();
}

export class LockRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(leaseOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
