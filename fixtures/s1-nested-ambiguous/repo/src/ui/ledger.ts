export interface BookingOptions {
  currency: number;
}

const DEFAULT_CURRENCY = 8;

/** Used to book an amount on two accounts. */
export function bookingOf(value: string, options?: Partial<BookingOptions>): string {
  const currency = options?.currency ?? DEFAULT_CURRENCY;
  return value.slice(0, currency * 4).trim();
}

export class LedgerRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(bookingOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
