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
