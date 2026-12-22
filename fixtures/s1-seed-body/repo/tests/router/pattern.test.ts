import { describe, expect, it } from "vitest";
import { Routing } from "../../src/router/pattern";

describe("PatternRouter", () => {
  it("returns the value of a parameter", () => {
    const router = new Routing.PatternRouter<string>();
    router.add("GET", "/users/:id", "user");
    expect(router.match("GET", "/users/7")).toEqual({ handler: "user", params: { id: "7" } });
  });

  it("falls back to ALL", () => {
    const router = new Routing.PatternRouter<string>();
    router.add("ALL", "/health", "health");
    expect(router.match("POST", "/health")?.handler).toBe("health");
  });
});
