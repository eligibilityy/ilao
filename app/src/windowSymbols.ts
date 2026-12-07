const svg = (body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;

const screen = `<rect x="2" y="4" width="20" height="16" rx="2.5"/>`;
const [left, top, width, height] = [4.5, 6.5, 15, 11];
const [half, halfHeight] = [7, 5];
const filled = (x: number, y: number, width: number, height: number) =>
  `<rect x="${x}" y="${y}" width="${width}" height="${height}" rx="1" fill="currentColor" stroke="none"/>`;

export const WINDOW_SYMBOLS = {
  windowLeftHalf: svg(screen + filled(left, top, half, height)),
  windowRightHalf: svg(screen + filled(left + width - half, top, half, height)),
  windowTopHalf: svg(screen + filled(left, top, width, halfHeight)),
  windowBottomHalf: svg(screen + filled(left, top + height - halfHeight, width, halfHeight)),
  windowMaximize: svg(screen + filled(left, top, width, height)),
  windowAlmostMaximize: svg(screen + filled(6, 8, 12, 8)),
  windowCenter: svg(screen + filled(8.5, 9.5, 7, 5)),
  windowRestore: svg(screen + `<rect x="7" y="8.5" width="10" height="7" rx="1"/>`),
  windowNextDisplay: svg(
    `<rect x="1.5" y="6" width="9" height="8" rx="1.5"/><rect x="13.5" y="6" width="9" height="8" rx="1.5"/>` +
      filled(15.5, 8, 5, 4) +
      `<path d="M6 18h12M15 16l3 2-3 2"/>`,
  ),
};
