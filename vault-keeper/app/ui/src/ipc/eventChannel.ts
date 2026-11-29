type Unlisten = () => void;
type Listen<T> = (receive: (event: T) => void) => Promise<Unlisten>;

/** Keep one native listener per backend, even while subscriptions overlap. */
export function shareEventListener<T>(listen: Listen<T>): Listen<T> {
  const subscribers = new Set<(event: T) => void>();
  let unlisten: Unlisten | undefined;
  let attaching: Promise<void> | undefined;
  return async (receive) => {
    // Each call owns its own subscription, including repeated callbacks.
    const subscriber = (event: T) => receive(event);
    subscribers.add(subscriber);
    try {
      if (!unlisten && !attaching) {
        attaching = Promise.resolve()
          .then(() => listen((event) => {
            for (const notify of [...subscribers]) {
              try {
                notify(event);
              } catch (error) {
                console.error("Vault Keeper : réception d’un événement impossible", error);
              }
            }
          }))
          .then((detach) => { unlisten = detach; })
          .finally(() => { attaching = undefined; });
      }
      await attaching;
    } catch (error) {
      subscribers.delete(subscriber);
      throw error;
    }

    return () => {
      subscribers.delete(subscriber);
      if (subscribers.size === 0 && unlisten) {
        const detach = unlisten;
        unlisten = undefined;
        detach();
      }
    };
  };
}

/** Retry a failed attachment and detach even if registration resolves after cleanup. */
export function subscribeWithRetry<T>(
  listen: Listen<T>,
  receive: (event: T) => void,
  onConnected: () => void,
  onFailure?: (error: unknown) => void,
): Unlisten {
  let stopped = false;
  let detach: Unlisten | undefined;
  let retry: ReturnType<typeof setTimeout> | undefined;
  const connect = async () => {
    try {
      const unlisten = await listen((event) => {
        if (!stopped) receive(event);
      });
      if (stopped) {
        unlisten();
        return;
      }
      detach = unlisten;
    } catch (error) {
      if (!stopped) {
        retry = setTimeout(connect, 2000);
        onFailure?.(error);
      }
      return;
    }
    onConnected();
  };
  void connect();
  return () => {
    stopped = true;
    clearTimeout(retry);
    detach?.();
  };
}
