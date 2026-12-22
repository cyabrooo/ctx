export class Gateway {
  async send(amount: number): Promise<string> {
    return `tx-${amount}`;
  }
}
