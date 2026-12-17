import windowSvg from "lucide-static/icons/app-window.svg?raw";
import shieldSvg from "lucide-static/icons/shield.svg?raw";
import folderSvg from "lucide-static/icons/folder.svg?raw";
import copySvg from "lucide-static/icons/copy.svg?raw";
import globeSvg from "lucide-static/icons/globe.svg?raw";
import textSvg from "lucide-static/icons/text.svg?raw";
import settingsSvg from "lucide-static/icons/settings.svg?raw";
import clipboardSvg from "lucide-static/icons/clipboard.svg?raw";
import searchSvg from "lucide-static/icons/search.svg?raw";
import powerSvg from "lucide-static/icons/power.svg?raw";
import moonSvg from "lucide-static/icons/moon.svg?raw";
import sunSvg from "lucide-static/icons/sun.svg?raw";
import lockSvg from "lucide-static/icons/lock.svg?raw";
import trashSvg from "lucide-static/icons/trash-2.svg?raw";
import refreshSvg from "lucide-static/icons/refresh-cw.svg?raw";
import smileSvg from "lucide-static/icons/smile.svg?raw";
import quoteSvg from "lucide-static/icons/text-quote.svg?raw";
import calculatorSvg from "lucide-static/icons/calculator.svg?raw";
import fileSvg from "lucide-static/icons/file.svg?raw";
import imageSvg from "lucide-static/icons/image.svg?raw";
import plusSvg from "lucide-static/icons/plus.svg?raw";
import noteSvg from "lucide-static/icons/sticky-note.svg?raw";
import pinSvg from "lucide-static/icons/pin.svg?raw";
import pinOffSvg from "lucide-static/icons/pin-off.svg?raw";
import archiveSvg from "lucide-static/icons/archive.svg?raw";
import archiveRestoreSvg from "lucide-static/icons/archive-restore.svg?raw";
import gitPullRequestSvg from "lucide-static/icons/git-pull-request.svg?raw";
import circleDotSvg from "lucide-static/icons/circle-dot.svg?raw";
import bookMarkedSvg from "lucide-static/icons/book-marked.svg?raw";
import pencilSvg from "lucide-static/icons/pencil.svg?raw";
import externalLinkSvg from "lucide-static/icons/external-link.svg?raw";
import checkSvg from "lucide-static/icons/check.svg?raw";
import closeSvg from "lucide-static/icons/x.svg?raw";
import infoSvg from "lucide-static/icons/info.svg?raw";
import playSvg from "lucide-static/icons/play.svg?raw";
import timerSvg from "lucide-static/icons/timer.svg?raw";
import pauseSvg from "lucide-static/icons/pause.svg?raw";
import restartSvg from "lucide-static/icons/rotate-ccw.svg?raw";
import bookSvg from "lucide-static/icons/book-open.svg?raw";
import keyboardSvg from "lucide-static/icons/keyboard.svg?raw";
import paletteSvg from "lucide-static/icons/palette.svg?raw";
import listSvg from "lucide-static/icons/list.svg?raw";
import toggleLeftSvg from "lucide-static/icons/toggle-left.svg?raw";
import toggleRightSvg from "lucide-static/icons/toggle-right.svg?raw";
import typeSvg from "lucide-static/icons/type.svg?raw";
import clipboardPasteSvg from "lucide-static/icons/clipboard-paste.svg?raw";
import listXSvg from "lucide-static/icons/list-x.svg?raw";
import circleCheckSvg from "lucide-static/icons/circle-check.svg?raw";
import circleSvg from "lucide-static/icons/circle.svg?raw";
import circleXSvg from "lucide-static/icons/circle-x.svg?raw";
import octagonXSvg from "lucide-static/icons/octagon-x.svg?raw";
import arrowRightSvg from "lucide-static/icons/arrow-right.svg?raw";
import linkSvg from "lucide-static/icons/link.svg?raw";
import pipetteSvg from "lucide-static/icons/pipette.svg?raw";
import screenshotSvg from "lucide-static/icons/fullscreen.svg?raw";
import nextTrackSvg from "lucide-static/icons/skip-forward.svg?raw";
import previousTrackSvg from "lucide-static/icons/skip-back.svg?raw";
import volumeUpSvg from "lucide-static/icons/volume-2.svg?raw";
import volumeDownSvg from "lucide-static/icons/volume-1.svg?raw";
import volumeMuteSvg from "lucide-static/icons/volume-x.svg?raw";
import type { Symbol } from "./bindings/Symbol";
import { WINDOW_SYMBOLS } from "./windowSymbols";

const CIRCLE_CHECK_FILLED = `<svg viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd"><path d="M12 1a11 11 0 1 0 0 22a11 11 0 0 0 0-22ZM8.293 12.707 11 15.414l4.707-4.707a1 1 0 0 0-1.414-1.414L11 12.586l-1.293-1.293a1 1 0 0 0-1.414 1.414Z"/></svg>`;

const PLAY_PAUSE = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 5.5v13a1 1 0 0 0 1.5.86l8.5-6.5a1 1 0 0 0 0-1.72l-8.5-6.5A1 1 0 0 0 3 5.5Z"/><path d="M17 5v14"/><path d="M21 5v14"/></svg>`;

export const SYMBOLS: Record<Symbol, string> = {
  window: windowSvg,
  shield: shieldSvg,
  folder: folderSvg,
  copy: copySvg,
  globe: globeSvg,
  text: textSvg,
  settings: settingsSvg,
  clipboard: clipboardSvg,
  search: searchSvg,
  power: powerSvg,
  moon: moonSvg,
  sun: sunSvg,
  lock: lockSvg,
  trash: trashSvg,
  refresh: refreshSvg,
  smile: smileSvg,
  quote: quoteSvg,
  calculator: calculatorSvg,
  file: fileSvg,
  image: imageSvg,
  plus: plusSvg,
  pencil: pencilSvg,
  externalLink: externalLinkSvg,
  check: checkSvg,
  close: closeSvg,
  info: infoSvg,
  play: playSvg,
  keyboard: keyboardSvg,
  palette: paletteSvg,
  list: listSvg,
  toggleLeft: toggleLeftSvg,
  toggleRight: toggleRightSvg,
  type: typeSvg,
  clipboardPaste: clipboardPasteSvg,
  listX: listXSvg,
  circleX: circleXSvg,
  circle: circleSvg,
  circleCheck: circleCheckSvg,
  circleCheckFilled: CIRCLE_CHECK_FILLED,
  octagonX: octagonXSvg,
  arrowRight: arrowRightSvg,
  link: linkSvg,
  timer: timerSvg,
  pause: pauseSvg,
  restart: restartSvg,
  book: bookSvg,
  note: noteSvg,
  pin: pinSvg,
  pinOff: pinOffSvg,
  archive: archiveSvg,
  archiveRestore: archiveRestoreSvg,
  gitPullRequest: gitPullRequestSvg,
  circleDot: circleDotSvg,
  bookMarked: bookMarkedSvg,
  pipette: pipetteSvg,
  screenshot: screenshotSvg,
  playPause: PLAY_PAUSE,
  nextTrack: nextTrackSvg,
  previousTrack: previousTrackSvg,
  volumeUp: volumeUpSvg,
  volumeDown: volumeDownSvg,
  volumeMute: volumeMuteSvg,
  ...WINDOW_SYMBOLS,
};
