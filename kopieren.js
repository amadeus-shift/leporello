// Der Knopf neben der Lightning-Adresse. Ohne JavaScript bleibt er versteckt.
for (const knopf of document.querySelectorAll('.kopieren')) {
  const schrift = knopf.firstElementChild, vorher = schrift.textContent;
  let uhr;
  knopf.hidden = !navigator.clipboard;
  knopf.addEventListener('click', async () => {
    try { await navigator.clipboard.writeText(knopf.dataset.text); } catch { return; }
    schrift.textContent = knopf.dataset.fertig;
    clearTimeout(uhr);
    uhr = setTimeout(() => { schrift.textContent = vorher; }, 2000);
  });
}
