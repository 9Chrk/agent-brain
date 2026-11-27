import { describe, expect, it } from "vitest";
import { mockBackend } from "./mock";

describe("mock : relance en masse", () => {
  it("retryFailed remet les jobs échoués en file et renvoie leur nombre", async () => {
    const b = mockBackend();
    const [first] = await b.listJobs(undefined, 10);
    first.state = "failed";
    first.attempts = 3;
    first.last_error = "boum";
    expect(await b.retryFailed()).toBe(1);
    expect(first.state).toBe("queued");
    expect(first.attempts).toBe(0);
    expect(await b.retryFailed()).toBe(0);
  });
});
