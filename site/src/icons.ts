import { WINDOW_SYMBOLS } from "../../app/src/windowSymbols";
import appWindow from "@coolicons/svg/fill/round/window.svg?raw";
import book from "@coolicons/svg/fill/round/book.svg?raw";
import calculator from "@coolicons/svg/fill/round/calculator.svg?raw";
import clipboard from "@coolicons/svg/fill/round/clipboard.svg?raw";
import command from "@coolicons/svg/fill/round/command.svg?raw";
import download from "@coolicons/svg/fill/round/download.svg?raw";
import externalLink from "@coolicons/svg/fill/round/external-link.svg?raw";
import feather from "@coolicons/svg/fill/round/feather.svg?raw";
import folder from "@coolicons/svg/fill/round/folder.svg?raw";
import github from "@coolicons/svg/fill/round/github.svg?raw";
import globe from "@coolicons/svg/fill/round/globe.svg?raw";
import keyboard from "@coolicons/svg/fill/round/keyboard.svg?raw";
import layoutGrid from "@coolicons/svg/fill/round/grid.svg?raw";
import link from "@coolicons/svg/fill/round/link.svg?raw";
import palette from "@coolicons/svg/fill/round/palette.svg?raw";
import panels from "@coolicons/svg/fill/round/panel-left.svg?raw";
import power from "@coolicons/svg/fill/round/power.svg?raw";
import puzzle from "@coolicons/svg/fill/round/puzzle.svg?raw";
import search from "@coolicons/svg/fill/round/search.svg?raw";
import settings from "@coolicons/svg/fill/round/settings.svg?raw";
import shieldCheck from "@coolicons/svg/fill/round/shield-check.svg?raw";
import smile from "@coolicons/svg/fill/round/face-smile.svg?raw";
import textCursor from "@coolicons/svg/fill/round/text-cursor.svg?raw";
import timer from "@coolicons/svg/fill/round/timer.svg?raw";
import zap from "@coolicons/svg/fill/round/zap.svg?raw";
import circleCheck from "@coolicons/svg/fill/round/circle-check.svg?raw";
import plus from "@coolicons/svg/line/round/plus.svg?raw";
import arrowRight from "@coolicons/svg/line/round/arrow-right.svg?raw";
import chevronLeft from "@coolicons/svg/line/round/chevron-left.svg?raw";
import chevronRight from "@coolicons/svg/line/round/chevron-right.svg?raw";
import close from "@coolicons/svg/line/round/close.svg?raw";
import play from "@coolicons/svg/fill/round/play.svg?raw";

const store = `<svg viewBox="-3 -3 30 30" fill="currentColor" xmlns="http://www.w3.org/2000/svg"><path d="M5.04 0.6H18.96A2.4 2.4 0 0 1 21.18 2.1L24 8.4A3 3 0 0 1 18 8.4A3 3 0 0 1 12 8.4A3 3 0 0 1 6 8.4A3 3 0 0 1 0 8.4L2.82 2.1A2.4 2.4 0 0 1 5.04 0.6Z M2.64 13.32H21.36V19.8A3.6 3.6 0 0 1 17.76 23.4H6.24A3.6 3.6 0 0 1 2.64 19.8Z M7.62 16.86V19.5A1.26 1.26 0 0 0 10.14 19.5V16.86A1.26 1.26 0 0 0 7.62 16.86ZM13.86 16.86V19.5A1.26 1.26 0 0 0 16.38 19.5V16.86A1.26 1.26 0 0 0 13.86 16.86Z"/></svg>`;

export const ICONS = {
  ...WINDOW_SYMBOLS,
  appWindow,
  arrowRight,
  book,
  calculator,
  chevronLeft,
  chevronRight,
  circleCheck,
  clipboard,
  close,
  command,
  download,
  externalLink,
  feather,
  folder,
  github,
  globe,
  keyboard,
  layoutGrid,
  link,
  palette,
  panels,
  power,
  puzzle,
  search,
  settings,
  shieldCheck,
  smile,
  store,
  textCursor,
  timer,
  zap,
  play,
  plus,
};

export type IconName = keyof typeof ICONS;
