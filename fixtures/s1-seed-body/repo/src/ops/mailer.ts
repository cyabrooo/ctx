export interface EnvelopeOptions {
  attempts: number;
}

const DEFAULT_ATTEMPTS = 6;

/** Used to hand an envelope to the relay. */
export function envelopeOf(value: string, options?: Partial<EnvelopeOptions>): string {
  const attempts = options?.attempts ?? DEFAULT_ATTEMPTS;
  return value.slice(0, attempts * 2).trim();
}

export class MailerRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(envelopeOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
