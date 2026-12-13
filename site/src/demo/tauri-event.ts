type Handler<T> = (event: { payload: T }) => void;

const handlers = new Map<string, Set<Handler<unknown>>>();

export async function listen<T>(name: string, handler: Handler<T>) {
  const set = handlers.get(name) ?? new Set();
  handlers.set(name, set);
  set.add(handler as Handler<unknown>);
  return () => set.delete(handler as Handler<unknown>);
}

export function emit<T>(name: string, payload: T) {
  handlers.get(name)?.forEach((h) => h({ payload }));
}
