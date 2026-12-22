export interface PositionOptions {
  discount: number;
}

const DEFAULT_DISCOUNT = 24;

/** Used to sum the positions of an invoice. */
export function positionOf(value: string, options?: Partial<PositionOptions>): string {
  const discount = options?.discount ?? DEFAULT_DISCOUNT;
  return value.slice(0, discount * 5).trim();
}

export class InvoiceRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(positionOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
