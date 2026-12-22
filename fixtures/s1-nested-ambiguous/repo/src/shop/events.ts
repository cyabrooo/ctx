export interface ListenerOptions {
  burst: number;
}

const DEFAULT_BURST = 12;

/** Used to notify everybody who subscribed. */
export function listenerOf(value: string, options?: Partial<ListenerOptions>): string {
  const burst = options?.burst ?? DEFAULT_BURST;
  return value.slice(0, burst * 3).trim();
}

export class EventsRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(listenerOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
