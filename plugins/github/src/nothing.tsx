import { Action, ActionPanel, type Icon, List, type Symbol, openSettings } from "@ilao/api";
import { TokenRefused } from "./github.ts";

export const symbol = (name: Symbol, color?: string): Icon => ({ type: "symbol", symbol: name, color });

export function Nothing({ problem, tryAgain, title }: { problem?: Error; tryAgain: () => void; title: string }) {
  if (problem instanceof TokenRefused) {
    return (
      <List.EmptyView
        title={problem.message}
        description="It's wrong or has expired. Press Enter to change it in Settings"
        icon={symbol("lock")}
        actions={
          <ActionPanel>
            <Action title="Open Settings" icon={symbol("settings")} onAction={openSettings} />
          </ActionPanel>
        }
      />
    );
  }
  if (problem) {
    return (
      <List.EmptyView
        title="Couldn't load from GitHub"
        description={problem.message}
        actions={
          <ActionPanel>
            <Action title="Try Again" icon={symbol("refresh")} onAction={tryAgain} />
          </ActionPanel>
        }
      />
    );
  }
  return <List.EmptyView title={title} />;
}
