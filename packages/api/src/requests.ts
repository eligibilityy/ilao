/// <reference path="./host.d.ts" />
interface Waiting {
  resolve(answer: string): void;
  reject(problem: Error): void;
}

const waiting = new Map<number, Waiting>();

export function send(request: string): Promise<string> {
  const id = __ilao.fetch(request);
  return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
}

export function fetched(id: number, answer?: string, problem?: string): void {
  const request = waiting.get(id);
  waiting.delete(id);
  if (answer === undefined) request?.reject(new Error(problem));
  else request?.resolve(answer);
}
