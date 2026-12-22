export interface StepOptions {
  last: number;
}

const DEFAULT_LAST = 21;

/** Used to go to the next step. */
export function stepOf(value: string, options?: Partial<StepOptions>): string {
  const last = options?.last ?? DEFAULT_LAST;
  return value.slice(0, last * 2).trim();
}

export class WizardRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(stepOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
