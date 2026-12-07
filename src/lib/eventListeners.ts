export function trackEventListeners(
  registrations: Promise<() => void>[],
  onError: () => void,
): () => void {
  let disposed = false;
  const listeners: Array<() => void> = [];
  void Promise.all(registrations.map(async (registration) => {
    const unlisten = await registration;
    if (disposed) unlisten();
    else listeners.push(unlisten);
  })).catch(() => {
    if (!disposed) onError();
  });

  return () => {
    disposed = true;
    listeners.splice(0).forEach((unlisten) => unlisten());
  };
}
