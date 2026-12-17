import { type ArgumentValues, definePlugin, hud, setVolume, showToast, system } from "@ilao/api";

function setVolumeTo(_query: string, typed: ArgumentValues) {
  const level = typed.level?.trim().match(/^(-?\d+(?:\.\d+)?)\s*%?$/)?.[1];
  if (level === undefined) {
    showToast({ style: "problem", title: "Type a volume from 0 to 100" });
    return;
  }
  const volume = Math.round(Math.min(Math.max(Number(level), 0), 100));
  setVolume(volume);
  hud(`Volume ${volume}%`);
}

export default definePlugin({
  commands: {
    "play-pause": () => system("play-pause"),
    "next-track": () => system("next-track"),
    "previous-track": () => system("previous-track"),
    "volume-up": () => system("volume-up"),
    "volume-down": () => system("volume-down"),
    "toggle-mute": () => system("toggle-mute"),
    "set-volume": setVolumeTo,
  },
});
