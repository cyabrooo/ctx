import { expect, it } from "vitest";
import { Wire } from "../../src/wire/codec";

it("codec keeps the length", () => {
  const codec = new Wire.Binary.Codec();
  expect(codec.decode(codec.encode(new Uint8Array([1, 2, 3]))).length).toBe(3);
});
