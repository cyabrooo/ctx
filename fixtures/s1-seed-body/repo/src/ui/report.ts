export interface SectionOptions {
  start: number;
}

const DEFAULT_START = 9;

/** Used to number the sections of a report. */
export function sectionOf(value: string, options?: Partial<SectionOptions>): string {
  const start = options?.start ?? DEFAULT_START;
  return value.slice(0, start * 5).trim();
}

export class ReportRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(sectionOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
