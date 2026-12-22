export interface RowOptions {
  columns: number;
}

const DEFAULT_COLUMNS = 14;

/** Used to quote a row for export. */
export function rowOf(value: string, options?: Partial<RowOptions>): string {
  const columns = options?.columns ?? DEFAULT_COLUMNS;
  return value.slice(0, columns * 5).trim();
}

export class CsvRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(rowOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
