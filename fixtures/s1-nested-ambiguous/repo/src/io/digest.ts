export interface ChunkOptions {
  rounds: number;
}

const DEFAULT_ROUNDS = 21;

/** Used to feed a chunk into the running checksum. */
export function chunkOf(value: string, options?: Partial<ChunkOptions>): string {
  const rounds = options?.rounds ?? DEFAULT_ROUNDS;
  return value.slice(0, rounds * 2).trim();
}

export class DigestRegistry {
  private readonly items: string[] = [];

  remember(value: string): number {
    this.items.push(chunkOf(value));
    return this.items.length;
  }

  latest(): string | undefined {
    return this.items[this.items.length - 1];
  }
}
