import { cache, showToast, useEffect, useState } from "@ilao/api";
import { TokenRefused, currentToken } from "./github.ts";

interface Entry<T> {
  tokenHash: number;
  data: T;
}

export interface Loaded<T> {
  data?: T;
  problem?: Error;
}

let loads = 0;
const answered = new Map<string, number>();

function hashOf(token: string): number {
  let hash = 0;
  for (const char of token) hash = (Math.imul(hash, 31) + char.charCodeAt(0)) | 0;
  return hash;
}

export function useSaved<T>(
  key: string | undefined,
  load: (token: string) => Promise<T>,
): Loaded<T> & { tryAgain: () => void } {
  const [loaded, setLoaded] = useState<Record<string, Loaded<T>>>({});
  const [tries, setTries] = useState(0);
  useEffect(() => {
    if (!key) return;
    let showing = true;
    const change = (part: Loaded<T>) => setLoaded((all) => ({ ...all, [key]: { ...all[key], ...part } }));
    const token = currentToken();
    const tokenHash = hashOf(token);
    const entry = cache.get<Entry<T>>(key);
    const saved = entry?.tokenHash === tokenHash ? entry.data : undefined;
    change({ data: saved, problem: undefined });
    const turn = ++loads;
    const isLatest = () => {
      if (turn < (answered.get(key) ?? 0) || token !== currentToken()) return false;
      answered.set(key, turn);
      return true;
    };
    load(token).then(
      (data) => {
        if (!isLatest()) return;
        cache.set(key, { tokenHash, data });
        change({ data, problem: undefined });
      },
      (problem: Error) => {
        if (!isLatest()) return;
        change({ problem });
        if (showing && saved && !(problem instanceof TokenRefused)) {
          showToast({ style: "problem", title: "Couldn't refresh", message: problem.message });
        }
      },
    );
    return () => {
      showing = false;
    };
  }, [key, tries]);
  return { ...(key ? loaded[key] : undefined), tryAgain: () => setTries((n) => n + 1) };
}

export function toShow<T>({ data, problem }: Loaded<T>): Loaded<T> {
  if (problem instanceof TokenRefused) return { problem };
  return data ? { data } : { problem };
}
