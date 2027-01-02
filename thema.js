// Hell/Dunkel-Schalter. Ohne eigene Wahl folgt die Seite dem Gerät.
// Statt die Farben doppelt zu pflegen, werden die vorhandenen Abfragen «prefers-color-scheme: dark» umgestellt.
(() => {
  const geraet = matchMedia("(prefers-color-scheme: dark)");
  let wahl = null;
  try { wahl = localStorage.getItem("thema"); } catch {}
  const abfragen = [];
  const merken = (ziel, feld) => {
    const m = ziel[feld].match(/prefers-color-scheme: (dark|light)/);
    if (m) abfragen.push({ ziel, feld, dunkel: m[1] === "dark", vorher: ziel[feld] });
  };
  const istDunkel = () => (wahl ? wahl === "dunkel" : geraet.matches);
  const anwenden = () => {
    for (const a of abfragen) a.ziel[a.feld] = !wahl ? a.vorher : a.dunkel === istDunkel() ? "all" : "not all";
    document.documentElement.style.colorScheme = !wahl ? "" : istDunkel() ? "dark" : "light";
    document.querySelector(".thema")?.setAttribute("aria-pressed", istDunkel());
  };
  for (const blatt of document.styleSheets)
    for (const regel of blatt.cssRules) if (regel.media) merken(regel.media, "mediaText");
  anwenden();
  document.addEventListener("DOMContentLoaded", () => {
    document.querySelectorAll("source[media], meta[name=theme-color]").forEach((e) => merken(e, "media"));
    const knopf = document.querySelector(".thema");
    knopf.hidden = false;
    knopf.addEventListener("click", () => {
      wahl = istDunkel() ? "hell" : "dunkel";
      try { localStorage.setItem("thema", wahl); } catch {}
      anwenden();
    });
    geraet.addEventListener("change", anwenden);
    anwenden();
  });
})();
