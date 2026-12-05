import { definePlugin, system } from "@spotlight/api";

export default definePlugin({
  commands: {
    "lock-screen": () => system("lock"),
    sleep: () => system("sleep"),
    restart: () => system("restart"),
    "shut-down": () => system("shut-down"),
    "sign-out": () => system("sign-out"),
    "empty-recycle-bin": () => system("empty-recycle-bin"),
  },
});
