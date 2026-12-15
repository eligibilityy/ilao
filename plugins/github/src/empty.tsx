import { Action, ActionPanel, List, openSettings } from "@ilao/api";
import { TokenRefused } from "./github.ts";
import { symbol } from "./icons.ts";

export function OpenSettings() {
  return <Action title="Open Settings" icon={symbol("settings")} onAction={openSettings} />;
}

export function EmptyView({ problem, tryAgain, title }: { problem?: Error; tryAgain: () => void; title: string }) {
  if (problem instanceof TokenRefused) {
    return (
      <List.EmptyView
        title={problem.message}
        description="It's wrong or has expired. Press Enter to change it in Settings"
        icon={symbol("lock")}
        actions={
          <ActionPanel>
            <OpenSettings />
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
