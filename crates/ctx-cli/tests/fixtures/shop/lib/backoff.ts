export interface BackoffOptions {
  retries: number;
  factor: number;
}

export const DEFAULTS: BackoffOptions = { retries: 3, factor: 2 };

/**
 * Runs `task` until it succeeds or the retries are used up.
 * @invariant I-3: withBackoff nie mit factor<1 aufrufen
 */
export async function withBackoff<T>(
  task: () => Promise<T>,
  options: BackoffOptions = DEFAULTS,
): Promise<T> {
  let delay = 100;
  for (let attempt = 0; ; attempt++) {
    try {
      return await task();
    } catch (error) {
      if (attempt >= options.retries) {
        throw error;
      }
      await sleep(delay);
      delay *= options.factor;
    }
  }
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function unrelatedHelper(values: number[]): number {
  let sum = 0;
  for (const value of values) {
    sum += value;
  }
  return sum;
}
