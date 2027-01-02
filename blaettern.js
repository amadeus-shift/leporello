// Die Seite bleibt beim Handy stehen, und beim Weiterscrollen wechseln die Ansichten.
// Ohne JavaScript, bei «weniger Bewegung» oder auf sehr niedrigen Fenstern wählt man sie einfach an.
(() => {
  const halt = document.querySelector(".halt");
  if (!halt || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const fest = halt.firstElementChild;
  const wahl = [...halt.querySelectorAll("input")];
  const hoch = matchMedia("(min-height: 32rem)");
  const oben = () => parseFloat(getComputedStyle(fest).top) || 0;
  const weg = () => halt.offsetHeight - fest.offsetHeight;
  const folgen = () => {
    if (!halt.classList.contains("an")) return;
    const anteil = (oben() - halt.getBoundingClientRect().top) / weg();
    const i = Math.min(wahl.length - 1, Math.max(0, Math.floor(anteil * wahl.length)));
    wahl[i].checked = true;
  };
  const einrichten = () => { halt.classList.toggle("an", hoch.matches); folgen(); };
  // Wer eine Ansicht wählt, wird an die passende Stelle gebracht
  wahl.forEach((w, i) => w.addEventListener("change", () => {
    if (!halt.classList.contains("an")) return;
    const ziel = halt.getBoundingClientRect().top + scrollY - oben() + ((i + 0.5) / wahl.length) * weg();
    scrollTo({ top: ziel, behavior: "instant" });
  }));
  addEventListener("scroll", folgen, { passive: true });
  addEventListener("resize", folgen);
  hoch.addEventListener("change", einrichten);
  einrichten();
})();
