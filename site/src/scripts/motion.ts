const reveal = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add("in");
      reveal.unobserve(entry.target);
    }
  },
  { rootMargin: "0px 0px -8% 0px" },
);
document.querySelectorAll("[data-reveal]").forEach((el) => reveal.observe(el));

const nav = document.querySelector(".nav");
const onScroll = () => nav?.classList.toggle("scrolled", window.scrollY > 8);
window.addEventListener("scroll", onScroll, { passive: true });
onScroll();

function press(el: Element) {
  el.classList.add("pressed");
  window.setTimeout(() => el.classList.remove("pressed"), 160);
}

window.addEventListener("keydown", (e) => {
  if (e.ctrlKey || e.altKey || e.metaKey || e.repeat || e.key.toLowerCase() !== "d") return;
  if (e.target instanceof HTMLElement && e.target.closest("input, textarea, [contenteditable]")) return;
  const download = document.querySelector<HTMLAnchorElement>("[data-download]");
  if (!download) return;
  document.querySelectorAll("[data-download], [data-press-d]").forEach(press);
  window.setTimeout(() => download.click(), 140);
});

const demo = document.querySelector<HTMLIFrameElement>("#demo");
document.querySelectorAll<HTMLButtonElement>("[data-try]").forEach((chip) => {
  chip.addEventListener("click", () => {
    const frame = demo?.contentWindow;
    if (!frame) return;
    frame.focus();
    frame.postMessage({ type: "ilao-demo-type", query: chip.dataset.try }, location.origin);
  });
});

const mascot = document.querySelector<HTMLElement>("[data-mascot]");
const face = mascot?.querySelector<SVGSVGElement>(".face");
if (mascot && face && matchMedia("(hover: hover)").matches) {
  const target = { x: 0, y: 0 };
  const eyes = { x: 0, y: 0 };
  let frame = 0;
  let last = 0;

  const follow = (time: number) => {
    const dt = Math.min(0.05, (time - (last || time)) / 1000);
    last = time;
    const pull = 1 - Math.exp(-dt * 32);
    eyes.x += (target.x - eyes.x) * pull;
    eyes.y += (target.y - eyes.y) * pull;
    mascot.style.setProperty("--look-x", `${eyes.x.toFixed(2)}px`);
    mascot.style.setProperty("--look-y", `${eyes.y.toFixed(2)}px`);
    const settled = Math.abs(target.x - eyes.x) < 0.05 && Math.abs(target.y - eyes.y) < 0.05;
    frame = settled ? 0 : requestAnimationFrame(follow);
    if (settled) last = 0;
  };

  const lookAt = (x: number, y: number) => {
    target.x = x;
    target.y = y;
    if (!frame) frame = requestAnimationFrame(follow);
  };

  window.addEventListener(
    "pointermove",
    (e) => {
      const box = face.getBoundingClientRect();
      const dx = e.clientX - (box.left + box.width / 2);
      const dy = e.clientY - (box.top + box.height / 2);
      const distance = Math.hypot(dx, dy) || 1;
      const reach = Math.min(1, distance / 140) * 14;
      lookAt((dx / distance) * reach, (dy / distance) * reach);
    },
    { passive: true },
  );
  document.documentElement.addEventListener("pointerleave", () => lookAt(0, 0));
}
