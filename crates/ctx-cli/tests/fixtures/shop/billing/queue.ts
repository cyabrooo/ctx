import { chargeAll } from "./retry";

type Handler = (payload: number[]) => Promise<unknown>;

const handlers: Record<string, Handler> = { charge: chargeAll };

export function dispatch(kind: string, payload: number[]): Promise<unknown> {
  return handlers[kind](payload);
}
