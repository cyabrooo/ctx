import { withBackoff } from "../lib/backoff";
import { Gateway } from "./gateway";

export class RetryPolicy {
  private gateway = new Gateway();

  constructor(private readonly factor: number) {}

  async charge(amount: number): Promise<string> {
    if (amount <= 0) {
      throw new RangeError("amount must be positive");
    }
    return withBackoff(() => this.gateway.send(amount), {
      retries: 5,
      factor: this.factor,
    });
  }

  describe(): string {
    return `factor ${this.factor}`;
  }
}

export function chargeAll(amounts: number[]): Promise<string[]> {
  const policy = new RetryPolicy(2);
  return Promise.all(amounts.map((amount) => policy.charge(amount)));
}

export function formatReceipt(id: string, amount: number): string {
  const euros = (amount / 100).toFixed(2);
  return `${id}: ${euros} EUR`;
}

export function parseReceipt(line: string): { id: string; amount: number } {
  const [id, rest] = line.split(": ");
  const euros = Number(rest.replace(" EUR", ""));
  return { id, amount: Math.round(euros * 100) };
}
