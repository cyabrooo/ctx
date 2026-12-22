import { chargeAll, RetryPolicy } from "./retry";

describe("RetryPolicy", () => {
  it("charges", async () => {
    const policy = new RetryPolicy(2);
    expect(await policy.charge(5)).toBe("tx-5");
  });
});

it("charges all", async () => {
  expect(await chargeAll([1, 2])).toEqual(["tx-1", "tx-2"]);
});
