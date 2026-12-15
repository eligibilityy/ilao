import { cache, showToast, useEffect, useState } from "@ilao/api";
import { TokenRefused, token } from "./github.ts";

interface Entry<T> {
  account: number;
  data: T;
}

export interface Loaded<T> {
  data?: T;
  problem?: Error;
}

function accountNow(): number {
  let hash = 0;
  for (const char of token()) hash = (Math.imul(hash, 31) + char.charCodeAt(0)) | 0;
  return hash;
}

export function useSaved<T>(key: string | undefined, load: () => Promise<T>): Loaded<T> & { tryAgain: () => void } {
  const [loaded, setLoaded] = useState<Record<string, Loaded<T>>>({});
  const [tries, setTries] = useState(0);
  useEffect(() => {
    if (!key) return;
    let showing = true;
    const change = (part: Loaded<T>) => setLoaded((all) => ({ ...all, [key]: { ...all[key], ...part } }));
    const account = accountNow();
    const entry = cache.get<Entry<T>>(key);
    const saved = entry?.account === account ? entry.data : undefined;
    change({ data: saved, problem: undefined });
    load().then(
      (data) => {
        cache.set(key, { account, data });
        change({ data, problem: undefined });
      },
      (problem: Error) => {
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
