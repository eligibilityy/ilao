const svg = (body: string) =>
  `<svg class="full-frame" xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none">${body}</svg>`;

const block = (x: number, y: number, width: number, height: number) =>
  `<rect x="${x}" y="${y}" width="${width}" height="${height}" rx="4" fill="currentColor"/>`;
const line = (path: string) =>
  `<path d="${path}" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>`;

export const WINDOW_SYMBOLS = {
  windowLeftHalf: svg(block(0, 0, 11, 24)),
  windowRightHalf: svg(block(13, 0, 11, 24)),
  windowTopHalf: svg(block(0, 0, 24, 11)),
  windowBottomHalf: svg(block(0, 13, 24, 11)),
  windowMaximize: svg(block(0, 0, 24, 24)),
  windowAlmostMaximize: svg(line("M13 3h8v8M21 3 3 21M11 21H3v-8")),
  windowCenter: svg(block(5, 6, 14, 12)),
  windowRestore: svg(block(0, 6, 18, 18) + line("M8 1.5h10.5a4 4 0 0 1 4 4V16")),
  windowNextDisplay: svg(line("M1.5 12h8.5M6 7.5l4.5 4.5L6 16.5") + block(14, 0, 10, 24)),
};
