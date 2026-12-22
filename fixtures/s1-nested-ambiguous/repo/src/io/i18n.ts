export interface MessageOptions {
  plural: number;
}

const DEFAULT_PLURAL = 10;

/** Used to look up a translated message. */
export function messageOf(value: string, options?: Partial<MessageOptions>): string {
  const plural = options?.plural ?? DEFAULT_PLURAL;
  return value.slice(0, plural * 1).trim();
}

export class I18nRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(messageOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
