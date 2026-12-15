import type { Icon, Symbol } from "@ilao/api";

export const symbol = (name: Symbol, color?: string): Icon => ({ type: "symbol", symbol: name, color });
