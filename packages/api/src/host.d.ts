declare const __spotlight: {
  open(target: string): void;
  showInExplorer(path: string): void;
  copy(text: string): void;
  setQuery(text: string): void;
  paste(text: string): void;
  hud(message: string): void;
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
  fetch(request: string): string;
};
