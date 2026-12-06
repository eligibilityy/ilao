// What the Plugin Host puts in every Plugin's QuickJS runtime.
declare const __spotlight: {
  open(target: string): void;
  copy(text: string): void;
  setQuery(text: string): void;
  paste(text: string): void;
  system(action: string): void;
  pushView(): void;
  popView(): void;
  storageGet(key: string): string | undefined;
  storageSet(key: string, json: string): void;
  storageRemove(key: string): void;
  cacheGet(key: string): string | undefined;
  cacheSet(key: string, json: string): void;
  cacheRemove(key: string): void;
  settings(): string;
};
