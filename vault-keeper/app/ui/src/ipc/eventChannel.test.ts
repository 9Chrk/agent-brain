import { describe, expect, it, vi } from "vitest";
import { shareEventListener, subscribeWithRetry } from "./eventChannel";

describe("abonnement aux événements du moteur", () => {
  it("autorise une nouvelle tentative après un échec partagé et nettoie les callbacks", async () => {
    const detach = vi.fn();
    let deliver: ((event: number) => void) | undefined;
    const native = vi.fn(async (receive: (event: number) => void) => {
      deliver = receive;
      return detach;
    }).mockRejectedValueOnce(new Error("IPC indisponible"));
    const listen = shareEventListener(native);
    const stale = vi.fn();
    const first = vi.fn();
    const second = vi.fn();

    const rejected = await Promise.allSettled([listen(stale), listen(stale)]);
    expect(rejected.map((result) => result.status)).toEqual(["rejected", "rejected"]);
    expect(native).toHaveBeenCalledTimes(1);

    const [stopFirst, stopSecond] = await Promise.all([listen(first), listen(second)]);
    expect(native).toHaveBeenCalledTimes(2);
    deliver?.(42);
    expect(stale).not.toHaveBeenCalled();
    expect(first).toHaveBeenCalledWith(42);
    expect(second).toHaveBeenCalledWith(42);
    stopFirst();
    expect(detach).not.toHaveBeenCalled();
    stopSecond();
    expect(detach).toHaveBeenCalledOnce();
  });

  it("réessaie une inscription en échec et rappelle la réconciliation", async () => {
    vi.useFakeTimers();
    try {
      const detach = vi.fn();
      const listen = vi.fn<(callback: (value: number) => void) => Promise<() => void>>()
        .mockRejectedValueOnce(new Error("IPC indisponible"))
        .mockResolvedValue(detach);
      const reconcile = vi.fn();
      const stop = subscribeWithRetry(listen, vi.fn(), reconcile);
      await vi.advanceTimersByTimeAsync(2000);
      expect(listen).toHaveBeenCalledTimes(2);
      expect(reconcile).toHaveBeenCalledOnce();
      stop();
      expect(detach).toHaveBeenCalledOnce();
    } finally {
      vi.useRealTimers();
    }
  });

  it("détache une inscription qui se termine après le démontage", async () => {
    const detach = vi.fn();
    let finish!: (detach: () => void) => void;
    const pending = new Promise<() => void>((resolve) => { finish = resolve; });
    const reconcile = vi.fn();
    const stop = subscribeWithRetry(() => pending, vi.fn(), reconcile);

    stop();
    finish(detach);
    await pending;
    expect(detach).toHaveBeenCalledOnce();
    expect(reconcile).not.toHaveBeenCalled();
  });
});
