export interface LetterOptions {
  folders: number;
}

const DEFAULT_FOLDERS = 17;

/** Used to file a letter under its sender. */
export function letterOf(value: string, options?: Partial<LetterOptions>): string {
  const folders = options?.folders ?? DEFAULT_FOLDERS;
  return value.slice(0, folders * 3).trim();
}

export class InboxRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(letterOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
