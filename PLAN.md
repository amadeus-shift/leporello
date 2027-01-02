# Leporello – Plan

Stand: 02.01.2027. Die App ist weitgehend gebaut und läuft in zwei Emulatoren; was noch nicht geprüft ist, steht in Abschnitt 15. Was nicht nachgewiesen ist, heisst **offen**, Zahlen ohne Messung heissen **Annahme** oder **Ziel**.

## 1. Was die App ist

Das Fotoalbum der Familie, nur auf den Geräten der Familie. Alle legen Bilder und Videos hinein, alle haben sie im Original, eine Reise ist ein Album in der Zeitleiste, wie im Regal.

Kein Konto, keine Werbung, kein Server mit Fotos, kein Tracking.

**Nicht in Version 1:** Bildbearbeitung, Gesichtserkennung, Chat, Ersatz für die Galerie des Handys.

## 2. Dein Massstab

Gesammelt aus früheren Apps. Jede Oberfläche wird daran geprüft.

| Du willst | Für Leporello heisst das |
|---|---|
| Ein Produkt für Endnutzer, keine Umwege | Einladen mit QR-Code. Keine Schlüssel, Netzwerke oder Server in der Oberfläche |
| Nicht zu viel auf der Startseite | Die Startseite ist die Zeitleiste mit einer Lupe. Darüber steht höchstens **eine** Hinweiskarte aufs Mal |
| Keine unnötigen Knöpfe, Dialoge, Einstellungen | Was die App selbst richtig machen kann, fragt sie nicht |
| Wie aus einem Guss | Eine Schrift, eine Art Karte, eine Art Hinweis. Braucht ein Text mehr Platz, bekommt er ihn |
| Es soll sich sofort anfühlen | Vorschaubilder sind lokal. Kein Warten aufs Netz beim Blättern |
| Schön, nicht wild, ohne Ruckeln | Bewegung folgt dem Finger. Zurück-Geste mit Vorschau, von der richtigen Seite |
| Sehen, bevor du entscheidest | Drei Bildvorschläge, du wählst oder mischst |
| Kein Gebastel | Eine App, ein Kern; nur die Verbindung zu Holochain ist austauschbar |
| Selber prüfen | Jede Änderung als Bild angesehen und am Handy bedient |

## 3. Bedienung

Unten drei Ziele: **Fotos**, **Alben**, **Familie**.

### Erster Start

Zwei grosse Knöpfe: **Familie gründen** oder **Beitreten** (Kamera). Nach dem Gründen fragt die App nur nach deinem Namen. Danach: leere Zeitleiste mit einem Satz und dem Plus-Knopf.

Davor klärt die App selbst, worüber sie sich verbindet (entschieden am 31.12.2026, `design/design-start.png`, gewählt):

- **Passender Volla Cloud Service vorhanden:** Eine Frage, «Mit Volla Cloud verbinden?». Es wird nichts nachgeladen.
- **Zu alt oder nicht vorhanden:** Die App lädt den eigenen Holochain-Teil nach, mit Fortschritt und ohne Technikfragen. Dafür braucht der erste Start Internet.
- Wer die Frage verneint, bekommt ebenfalls den eigenen Teil.
- Das Bild oben bleibt immer gleich, nur der untere Teil wechselt. Ohne Internet steht dort ein Hinweis; es geht von selbst weiter, ohne Knopf.
- Passt Volla Cloud erst später, erscheint über der Zeitleiste eine Karte mit «Verbinden» und «Später». Nach «Später» steht «Mit Volla Cloud verbinden» in den Einstellungen (Zeile dort noch nicht gezeichnet).

### Einladen

**Alle Mitglieder dürfen einladen** (entschieden am 30.12.2026). Damit es durchschaubar bleibt, steht bei jedem Mitglied, wer es eingeladen hat, und die Familie sieht eine Karte: «Neu dabei: Lina, eingeladen von Mama.»

**Ein Admin bestätigt jede neue Person** (entschieden am 30.12.2026). Vorher bekommt sie nichts Lesbares und keine Originale.

1. **Familie → Einladen** zeigt einen QR-Code.
2. Das andere Gerät scannt ihn.
3. Vor dem Beitreten steht: «Das Album braucht 4,2 GB. Frei sind 31 GB.» Familienname, einladende Person und Grösse stehen dafür im QR-Code.
4. Die neue Person sieht «Fast dabei».
5. Die Admins werden gefragt, einer genügt: «Lina will dazu, eingeladen von Papa.» Bestätigen mit Fingerabdruck oder Gerätesperre, oder ablehnen. Die Frage springt als **Pop-up** über jede Seite (entschieden am 31.12.2026); ein Punkt am Reiter reicht nicht. Daneben tippen heisst später, beim nächsten Öffnen kommt sie wieder.
6. Danach füllt sich die Zeitleiste, zuerst mit Vorschauen, dann mit Originalen.

### Bilder und Videos hineinlegen

Über «Teilen» aus jeder App oder über den Plus-Knopf mit Androids Bildauswahl. Die App braucht keinen Zugriff auf alle Fotos. Die Auswahl endet mit genau einer Frage: in welches Album. Zuoberst steht das Album, das zum Datum passt, dazu «Neues Album» und «Nur Zeitleiste» (mit Raster-Zeichen, kein Minus). Antippen genügt, es gibt keinen Bestätigungsknopf. Dasselbe Bild zweimal erkennt die App an der Prüfsumme und legt es nur einmal ab.

### Fotos (Zeitleiste)

- Nach Monaten, Neuestes oben. Zwei Finger ändern die Dichte.
- Ein Album, dessen Bilder innert dreier Monate liegen (Reise, Fest), ist ein eigener Block mit Titel, Titelbild und Zeitraum. Liegen sie weiter auseinander (Oma, Garten), bleibt jedes Bild an seinem Tag und das Album steht nur unter «Alben». Antippen klappt sie auf, **direkt in der Zeitleiste**. Aufgeklappt bleibt sie klar markiert: farbiger Buchrücken am Rand, getönter Grund, Kopf mit «Album» und eine Schlusszeile «Ende Tessin».
- Liegen viele Bilder dicht beieinander, fragt eine wegklickbare Karte: «Album daraus machen?» Grundlage ist das Datum. Androids Bildauswahl entfernt den Ort.

### Neu dabei

Hat jemand etwas hineingelegt, steht oben in den Fotos eine Karte: «Neu dabei, 15 Bilder von Lina und Papa.» Antippen zeigt sie nach Person und Tag. Nach dem Ansehen oder mit ✕ verschwindet sie.

### Mitteilungen

Android-Mitteilungen, wenn jemand handeln muss (an Admins, wenn jemand auf Bestätigung wartet, und an den Haupt-Admin bei einer Übernahme), und wenn jemand einen **Kommentar** schreibt (gewünscht am 01.01.2027); Antippen öffnet das Bild mit den Kommentaren. Keine für neue Bilder.

**Live-Mitteilung beim Abgleich** (gewünscht am 01.01.2027): «Synct mit Lina», ein Polaroid wandert schaukelnd von einem Gesicht zum anderen, mit «3 von 12 Bildern». Ab Android 16 als Live-Update in der Statusleiste, darunter als gewöhnliche Mitteilung mit Balken. Solange sie läuft, geht der Abgleich auch ausserhalb der App weiter. Sie zeigt nur die Familie, die gerade gewählt ist. Ohne Server kommen sie erst, wenn das Handy abgleicht, also unter Umständen Stunden später.

### Suche

Lupe oben in den Fotos, kein eigener Reiter. Gesucht wird nach Album, Monat, Jahr, Person (wer es hineingelegt hat) und Videos. Alles läuft lokal auf dem Handy. Nicht nach Bildinhalt, Gesichtern oder Ort.

### Betrachter

Wischen zum nächsten Bild, Zoomen, nach unten ziehen zum Schliessen. Unten nur **Teilen**, **In der Galerie speichern**, **Kommentare** und **Info**. Zum Teilen entsteht kurz eine unverschlüsselte Datei, die danach gelöscht wird.

Es wird **nie eine verkleinerte Fassung gezeigt**. Ist das Original noch unterwegs, erscheint ein Ladebild mit Fortschritt. Nur im Raster der Zeitleiste und Alben stehen kleine Vorschauen.

**Info:** Aufnahmezeit, wer es hineingelegt hat, Album, Grösse, dazu «Anderes Album» (dort steht auch «Nur Zeitleiste») und, wenn man darf, «Für alle löschen».

**Video:** Abspielen, Spulen, Teilen, Kommentare, Info. Es startet, wenn es ganz da ist. Im Raster tragen Videos ▶ und die Dauer.

### Kommentare

Gewünscht am 30.12.2026. Alle Mitglieder können Fotos und Videos kommentieren.

- Im Betrachter zwischen Teilen und Info, mit Anzahl. Öffnet ein Blatt von unten.
- Nur Text; Antworten, Bearbeiten und Emojis siehe unten.
- Neue Kommentare erscheinen in «Neu dabei» und als Android-Mitteilung.
- Löschen: wer ihn geschrieben hat oder ein Admin (meine Annahme, wie bei Fotos). Langes Drücken.
- Verschlüsselt wie alles, im Netz des Albums. Wandert ein Foto in ein anderes Album, wandern die Kommentare mit.
- **Fotobuch** (entschieden am 30.12.2026): Nur **ausgewählte** Kommentare werden Bildunterschriften. Beim Export eine Liste zum Anhaken, anfangs ist nichts angehakt. Gibt es keine Kommentare, entfällt der Schritt.

**Antworten, bearbeiten, Emojis** (gewünscht am 01.01.2027): Einen Kommentar antippen öffnet sechs Emojis und «Antworten», beim eigenen auch «Bearbeiten». Bearbeitete tragen «bearbeitet». Ein Emoji pro Person, auch fürs Bild selbst.

### Wer ist da, wer hat das Bild

Gewünscht am 01.01.2027. Ist jemand aus der Familie verbunden, erscheint in den Fotos eine Pille «Synct mit Lina»; fliessen Bilder, fliegen kleine Polaroids hindurch. In der Bildinfo steht wie im Messenger, bei wem das Original angekommen ist. Dafür meldet jedes Gerät gesammelt, welche Originale es hat.

### In der Galerie speichern

Gewünscht am 01.01.2027: im Betrachter und für mehrere gewählte Bilder. Legt das unveränderte Original nach «Bilder/Leporello», ab Android 10. Dort ist es nicht mehr verschlüsselt.

### Mehrere auswählen

Langes Drücken im Raster: **In Album**, **Teilen**, **Löschen** (nur, wenn man darf).

### Alben

Grosse Titelbilder, Neuestes oben. Ein Album hat Titel, Zeitraum (aus den Bildern) und Titelbild (wählbar). Langes Drücken verwaltet: umbenennen, Titelbild. Im geöffneten Album führt **⋯** zu **Exportieren**, **Vom Handy nehmen** und **Für alle löschen**.

### Texte zum Album und zum Tag

Gewünscht am 30.12.2026. Pro Album ein Text, pro Tag im Album ein Text.

- Der Albumtext steht unter dem Titelbild; ist er leer, steht dort «Etwas zum Album schreiben». Antippen öffnet ihn.
- Der Tagestext steht unter dem Datum, Stift daneben. Er ist auch in der ausgeklappten Reise in der Zeitleiste zu lesen.
- Beide kommen von selbst ins Fotobuch.
- Alle Mitglieder dürfen schreiben und ändern (entschieden am 30.12.2026), die neueste Fassung gilt. Schreiben zwei gleichzeitig, gewinnt die spätere.
- Bilder ohne Album haben keine Tagestexte.
- **Geänderter Text** (gewünscht am 30.12.2026): Ändert jemand einen Text, sieht die Person, die ihn geschrieben hat: «Papa hat deinen Text angepasst. Schau dir die Änderungen an.» Als Karte in «Neu dabei» und direkt beim Text.
  - Die Ansicht zeigt Gestrichenes und Neues. «Passt so» oder «Meinen Text zurückholen» (das Zurückholen ist mein Vorschlag).
  - Holt jemand den Text zurück, ist das wieder eine Änderung, und die andere Person bekommt denselben Hinweis.
  - Keine Android-Mitteilung, niemand muss handeln.

### Export

Pro Album, zwei Wege:

- **Fotobuch (PDF):** fertige A4-Seiten, nach Tagen geordnet, zum Drucken eines analogen Albums. Vorher ansehen; ausser der Auswahl der Kommentare gibt es nichts einzustellen. Videos kommen nicht hinein.
- **Originale:** alle Fotos und Videos unverändert in einen Ordner.

Exportierte Dateien sind nicht mehr verschlüsselt. Die App sagt das beim Export.

### Vom Handy nehmen

Gibt Speicher frei, die Familie behält alles.

- Geht **pro Album** (bei Bildern ohne Album pro Jahr), nicht pro einzelnem Bild: Holochain kann lokal nur ein ganzes Netz löschen.
- Das Album bleibt grau unter «Alben» und als grauer Block in der Zeitleiste. Dafür liegen Titel, Zeitraum und Titelbild im Familien-Netz. Antippen lädt es wieder, sobald ein Gerät erreichbar ist, das es hat.
- Nur erlaubt, wenn mindestens ein anderes Gerät das Album vollständig hat. Dafür meldet jedes Gerät im Familien-Netz, was es vollständig hat.
- Nehmen zwei Geräte dasselbe Album gleichzeitig weg und verlassen sich aufeinander, wäre es verloren. Darum muss das andere Gerät vorher zusagen, dass es das Album behält. Ohne Zusage bleibt es.
- Dieselbe Prüfung gilt für **Familie verlassen**: Im Hintergrund gibt das Gerät zuerst alles ab, was sonst niemand hat. Beim Entfernen einer Person warnt die App, wenn nur deren Gerät ein Album vollständig hat.
- Technik: Holochain 0.7.3 kann eine Netz-Kopie abschalten und löschen, samt Datenbanken, auch aus dem App-Code heraus. Am PC ausprobiert: Der Platz ist sofort frei.
- Beim Zurückholen tritt das Gerät dem Album mit einem **neuen Schlüssel** bei. Mit dem alten gab es Datenbankfehler, und nur 7 von 11 Bildern kamen in 40 s. Wer ein Bild hineingelegt hat, darf darum nicht allein am Holochain-Schlüssel hängen.

### Einstellungen (Zahnrad unter Familie)

Nur das Nötige: Dein Name · Deine Geräte · Über mobile Daten (aus) · Speicher · Mitteilungen (führt zu Android) · Automatisch aktualisieren (an) · Leporello unterstützen (Spenden, gewünscht am 01.01.2027, gleiche Wege wie in Voilà; nie als Aufforderung zwischendurch) · Über Leporello. «Verlassen» steht seit dem 01.01.2027 nicht mehr hier, sondern auf der Seite der Familie, die es betrifft. Sprache und Hell/Dunkel folgen dem Handy.

**Verlassen und löschen** (gewünscht am 01.01.2027), zuunterst auf der Seite «Familie», immer mit dem Namen der Familie:
- **«Muster» verlassen:** Die Familie verschwindet sofort von der Oberfläche. Im Hintergrund läuft es weiter, bis die anderen es wissen und alle Bilder haben, höchstens 30 Tage. Bis dahin steht sie unter den Familien als «Wird verlassen» und lässt sich behalten oder sofort löschen.
- **Mit mehreren Geräten geht nur dieses eine Gerät** (Fehler vom 01.01.2027): Bisher nahm «Verlassen» am PC die ganze Person heraus, also auch das Handy. Jetzt bleibt die Person auf den anderen Geräten dabei, samt Haupt-Admin. Erst mit dem letzten Gerät geht die Person.
- **Wer draussen ist,** sieht weder «Einladen» noch «Gerät hinzufügen», und die Technik lehnt es ebenfalls ab. Eine Anfrage an den Kern darf die App nie beenden.
- Der **Haupt-Admin** wählt dabei, wer die Rolle übernimmt.
- **Für alle löschen** kann nur der Haupt-Admin, mit Fingerabdruck. Alle sehen eine Karte und haben 30 Tage, um Bilder zu sichern; so lange kann er es zurücknehmen. Danach löscht jedes Gerät die Familie von selbst.
- Wer allein ist, löscht die Familie sofort. Wer entfernt wurde, löscht das Album von seinem Handy.
- Admins können die Familie **umbenennen**.

**Farben** (gewünscht am 01.01.2027): Bei mehreren Familien hat jede eine feste Farbe. Leiste und Auswahlknopf tragen sie; sie entsteht aus den Farben des Handys, unter GNOME aus dessen Akzentfarben. Sie gilt nur für dieses Gerät.

**Im Hintergrund** (gewünscht am 01.01.2027): Android empfängt auch nach dem Einschalten des Handys, abschaltbar in den Einstellungen. Arbeitet die App später mit der Volla Cloud, entfällt der Schalter, weil dann diese den Hintergrund übernimmt. Unter Linux startet Leporello nach dem Beitritt zu einer Familie beim Anmelden ohne Fenster mit, abschaltbar im Menü. Bei begrenztem Datenvolumen warten die Originale dort auf ein anderes Netz; «Trotzdem laden» hebt das auf.

### Speicher (unter Einstellungen)

Wie viel das Album braucht, wie viel frei ist, darunter die Alben nach Grösse. Antippen nimmt ein Album vom Handy (mit Rückfrage).

### Familie

Mitglieder mit dem Stand in Worten: «Alles da», «12 Bilder unterwegs», «Seit 5 Tagen nicht gesehen». Darunter Einladen, oben das Zahnrad.

**Gewähltes Design** (30.12.2026, `design/design-neu.png`, weitere Bildschirme in `design/design-weitere.png` und `design/design-fehlend.png`, Randfälle in `design/design-rand.png`, Export und Löschen in `design/design-export.png`, Bestätigung in `design/design-bestaetigen.png`, Admins in `design/design-admin.png`, Suche und Neues in `design/design-suche.png`, Übernahme und Mitteilungen in `design/design-uebernahme.png`, Einstellungen in `design/design-einstellungen.png`, Kommentare in `design/design-kommentare.png`, Bildunterschriften in `design/design-unterschriften.png`, Texte in `design/design-texte.png`, Änderungen in `design/design-aenderungen.png`, Geräte und Umzug in `design/design-geraete.png`, Start und Volla Cloud in `design/design-start.png`): Zeitleiste mit Reisen als Fotobuch, Alben als grosse Titelbilder, Einladen als Eintrittskarte.

**Weitere Familien und Gruppen** (gewünscht am 31.12.2026): Unter Familie steht «Weitere Familie oder Gruppe», zum Gründen oder Beitreten. Ab zwei steht über dem Seitentitel der Name der gezeigten, Antippen wechselt. Jede hat eigene Leute, Alben und Schlüssel; nichts davon erscheint in einer anderen. Anfragen springen auch auf, wenn gerade eine andere gezeigt wird. Beim Hineinlegen steht, wer die Bilder sieht.

Gestaltung: Material 3 Expressive mit den Systemfarben (bestätigt am 31.12.2026; die App soll ein Vorzeigestück dafür sein), hell und dunkel, kein floret-kit. Sprachen: Deutsch, Französisch, Italienisch, Rätoromanisch, Englisch.

**Weitere Sprachen** (gewünscht am 01.01.2027): alle von Voilà Speech, dazu Katalanisch, Galicisch, Baskisch, Irisch, Suaheli, Filipino, Nepalesisch, traditionelles Chinesisch und Rätoromanisch. Die Texte liegen in `lang/`, `lang/build.py` prüft sie und schreibt sie für Android und GNOME. Niemand mit der jeweiligen Muttersprache hat sie gelesen.

## 4. Aufbau

```
app/        Kotlin, Compose: Oberfläche, Bildauswahl, Hintergrundarbeit
  node      eigener Holochain-Teil (nachgeladen) | Volla Cloud Service
core/       Rust: Schlüssel, Verschlüsseln, Zeitleiste, Reise-Vorschlag, Abgleich-Stand
zomes/      Rust → WASM: Verzeichnis und Originale in Holochain
happ/       die eine gebaute .happ-Datei, mit Prüfsumme
```

Kotlin und Rust sprechen über UniFFI. Holochain hängt hinter **einer** Schnittstelle `Node` mit zwei Ausführungen: eigener Holochain-Teil oder Volla Cloud Service.

### Eine App, Holochain zum Nachladen

**Entschieden (31.12.2026):** Es gibt **eine** kleine App statt der zwei Varianten Standalone und Lite. Was fehlt, lädt sie beim ersten Start nach.

| | Grösse |
|---|---|
| App ohne Holochain | 5 MB (gemessen am 01.01.2027) |
| Eigener Holochain-Teil für arm64, gepackt | 13 MB, ausgepackt 57 MB (gemessen am 01.01.2027) |

- Der eigene Teil liegt beim selben GitHub-Release (`holochain-arm64-v8a-….xz`). Die signierte App kennt seine **Prüfsumme** und nimmt keinen anderen; eine eigene Unterschrift braucht er darum nicht.
- App und Holochain-Teil müssen zusammenpassen: Ein Update lädt beide, bevor es wechselt. Bleibt der Teil gleich, wird er nicht nochmals geladen.
- Nur für 64-Bit-Handys (arm64).
- **Späterer Wechsel zu Volla Cloud:** Sobald der Dienst passt, bietet die App das Verbinden an. Danach zieht sie im Hintergrund Album für Album um: auf demselben Handy hinübergeben, prüfen, auf der alten Seite löschen. Es braucht höchstens Platz für ein Album zusätzlich. Bricht etwas ab, bleibt die alte Seite, und die App macht dort weiter. Zum Schluss löscht sie den eigenen Teil.
- Für die Familie ist das Handy dabei ein weiteres Gerät derselben Person (Abschnitt 7, Geräte und Umzug).
- Bedingung: Volla liefert ein 0.7, das sich mit unserem versteht, und die .happ ist auf beiden Seiten gleich. **Noch nicht ausprobiert**; vorab am PC mit zwei Knoten durchspielen.
- Wer ein Volla-Handy hat, beginnt mit dem eigenen Teil und wechselt später.
- **Offen:** Der Play Store verbietet nachgeladenen Programmcode von ausserhalb. Dort müsste der Teil in der App stecken oder über Googles eigenen Weg kommen. Andere Läden prüfen.

### Versionen

Immer die neuste stabile: Am 30.12.2026 ist das Holochain **0.7.3**.

| | Stand |
|---|---|
| Eigener Teil | Grundlage ist der Zweig `main-0.7` von [android-service-runtime](https://github.com/holochain/android-service-runtime) (0.7.0); auf 0.7.3 heben wir ihn selbst. Der offizielle Baustein dafür braucht kein Tauri. Wir betten Holochain direkt ein, ohne eigenen Dienst dazwischen |
| Volla Cloud | Der veröffentlichte Volla-Dienst steht auf 0.6.1. Sein Zweig `0.7-migration` ist vom 24.8.2026 und enthält neuere Korrekturen nicht |

Der eigene Teil kommt zuerst. Volla Cloud folgt, sobald Volla einen Dienst mit 0.7 veröffentlicht.

## 5. Originale: alles über Holochain

**Entschieden (30.12.2026):** Alle bekommen das Original, unverändert, und alles läuft über Holochain. Damit gibt es nur einen Weg für Daten, und mit Volla Cloud läuft auch jedes Bild über die Volla Cloud.

- Videos gehen denselben Weg. Ein Video in 1080p braucht rund 130 MB pro Minute, also gut 130 Stücke.
- Jedes Original wird verschlüsselt und in Stücke von rund 1 MB geteilt (Grenze: 4 MB pro Eintrag).
- Ein Foto gilt erst als da, wenn alle Stücke da sind und die Prüfsumme stimmt.
- Liegen bleibt es nur in Holochains Datenbank. Die App legt keine zweite Kopie an und setzt beim Ansehen die Stücke im Arbeitsspeicher zusammen. **Offen:** ob das schnell genug ist.
- 100 Minuten Video sind noch einmal rund 13 GB. Das ist gerechnet, nicht gemessen.
- **Offen:** wie gut Holochain 20 GB und rund 25 000 Stücke auf einem Handy trägt. Gemessen sind bisher 2 GB am PC, siehe Phase 0.

### Netze

- Ein **Familien-Netz**: Mitglieder, Albenliste, Schlüssel.
- **Ein Netz pro Album** für dessen Fotos. Nur so wird Platz wirklich frei: «Vom Handy nehmen» löscht es auf einem Gerät.
- Fotos ohne Album kommen in ein Netz pro Jahr.
- Ein Foto in ein anderes Album zu verschieben heisst, es dort neu abzulegen.
- **Ein** Regelwerk für alle Netze (31.12.2026): Das Familien-Netz nennt in seinen Eigenschaften die Gründerin, und jedes Gerät weist sich mit einer Kette von Bestätigungen aus. Ein Album-Netz hat keine Gründerin; sein Kennwort reist nur verschlüsselt in der Familie.
- Rollen, Entfernen, Übernahme und Löschen rechnet jedes Gerät im Rust-Kern aus denselben Einträgen nach und kommt so überall zum gleichen Ergebnis. Holochain ändert und löscht selbst nie etwas.
- 31 Netze statt einem kosten am PC rund 240 MB mehr Arbeitsspeicher und im Leerlauf kaum Rechenzeit (ohne Gegenstelle gemessen). **Offen:** Akku auf dem Handy.

## 6. Daten

| Eintrag in Holochain | Inhalt (verschlüsselt, ausser den Verweisen) |
|---|---|
| Mitglied | Name, Einladungsnachweis, Bestätigung, Rolle |
| Gerät | Person, öffentlicher Schlüssel, Adresse für die Übertragung, abgemeldet |
| Schlüsselpaket | Familienschlüssel, für ein Gerät verpackt |
| Stand | welche Alben ein Gerät vollständig hat, letztes Öffnen der App |
| Übernahme | Antrag, Abbruch |
| Album | Titel, Zeitraum, Titelbild, Netz-Kennwort |
| Foto | Aufnahmezeit, Masse, Grösse, Prüfsumme, Verweise auf die Stücke, Vorschau (~30 kB) |
| Stück | rund 1 MB des Originals |
| Kommentar | Foto, Text, wer, wann |
| Text | Album oder Tag im Album, Inhalt, wer, wann |
| Entfernt | Verweis auf Foto oder Album |

- Zeitleiste und Alben rechnet der Rust-Kern aus diesen Einträgen. Er hält dafür einen eigenen lokalen Index, damit das Blättern nie auf Holochain wartet.
- Ändern zwei Personen gleichzeitig denselben Titel, gilt die spätere Änderung. Entfernungen widersprechen sich nicht.
- Regeln im Netz: Eingeladene dürfen nur anfragen, erst Bestätigte schreiben. Ein Bild löschen darf, wer es hineingelegt hat, und ein Admin.

## 7. Sicherheit

### Schlüssel

| Schlüssel | Wofür | Wo |
|---|---|---|
| Familienschlüssel (256 Bit Zufall) | daraus abgeleitet (HKDF): Texte, Vorschauen, Stücke (AES-256-GCM) | Android: verpackt mit einem Schlüssel im Keystore. Linux: Datei, nur für den eigenen Benutzer lesbar |
| Geräteschlüssel | Unterschriften in Holochain, Ed25519 | Keystore von Holochain |

Originale liegen **verschlüsselt** auf dem Gerät und werden erst beim Ansehen entschlüsselt. Es entsteht keine zweite Kopie.

### Einladung

Der QR-Code enthält Netzwerk-Kennwort und einen Einmal-Ausweis, abgeleitet aus dem Familienschlüssel, **aber keinen Familienschlüssel**. Das neue Gerät unterschreibt mit dem Ausweis seinen eigenen Schlüssel und veröffentlicht seinen öffentlichen Schlüssel (X25519 und ML-KEM-768). Erst wenn der Admin bestätigt, verpackt sein Gerät den Familienschlüssel für genau dieses Gerät. Er verpackt dabei auch die früheren Familienschlüssel, sonst blieben ältere Bilder unlesbar. Bis dahin sieht das neue Gerät im Familien-Netz nur Verschlüsseltes; die Kennwörter der Alben-Netze sind mitverschlüsselt. Der Code selbst geht nie übers Netz.

- Eine gewöhnliche Einladung gilt einmal, läuft aber nicht ab. Ohne Bestätigung eines Admins nützt sie niemandem.

- **Kein Zahlenvergleich** (entschieden: zu kompliziert). Folge: Ein weitergeleiteter Code mit dem Namen «Lina» sähe echt aus. Im Zweifel fragt der Admin bei Papa nach.
- Ist kein Admin erreichbar, wartet die neue Person.
- Auch nach einer Neuinstallation ohne anderes eigenes Gerät wird man wieder bestätigt.
- Wer ein entsperrtes Familienhandy hat, sieht trotzdem die Bilder darauf. Die Bestätigung verhindert nur neue Geräte.
- **Grenze:** Jedes Mitglied besitzt den Familienschlüssel. Wer ein Familienhandy nicht nur bedient, sondern technisch aufbricht, kann den Schlüssel herausholen und weitergeben. Dagegen hilft keine Bestätigung, nur Entfernen mit neuem Schlüssel.

### Wer was kann

| Wer | Kann | Kann nicht |
|---|---|---|
| Betreiber des Vermittlungsservers | IP-Adressen und Zeiten sehen | Inhalte lesen |
| Finder eines gesperrten Handys | nichts | — |
| Familienmitglied | alles sehen, weitergeben, alle Bilder ordnen, eigene Alben löschen, andere einladen und entfernen | fremde Bilder für alle löschen |
| Entferntes Mitglied | behalten, was es hat | Neues sehen |
| Künftiger Quantencomputer | Unterschriften fälschen | aufgezeichnete Inhalte lesen |

**Jemanden entfernen** dürfen **alle Mitglieder** (entschieden am 30.12.2026). Ausnahme: **Admins kann niemand entfernen.** Die Regeln im Netz prüfen das.

- Vorher eine Rückfrage, danach sehen alle: «Papa hat Lina entfernt.» Wieder einladen geht wie beim ersten Mal.
- Entfernen sich zwei gleichzeitig gegenseitig, gelten beide, und jemand anderes lädt sie neu ein.
- Danach gilt ein neuer Familienschlüssel, neue Alben bekommen neue Netze. Was die Person schon hat, behält sie. Bestehendes wird nicht neu veröffentlicht, das wären bis zu 20 GB.
- Der neue Schlüssel reist übers Netz. Damit das quantensicher bleibt, hat jedes Gerät ein Schlüsselpaar aus **X25519 und ML-KEM-768**, und der neue Schlüssel wird für jedes verbleibende Gerät einzeln verpackt.
- Wer freiwillig geht, macht den neuen Schlüssel für die anderen und kennt ihn darum. Ein Gerät, das bleibt, ersetzt ihn sofort durch einen eigenen.
- Fehlt einem Gerät der aktuelle Schlüssel und gibt ihn in 20 Sekunden niemand weiter, macht es einen neuen für alle. Sonst wäre es für immer stumm.
- **Nachträglich hereinlassen geht nicht:** Ein entferntes Gerät kann noch schreiben und zurückdatieren. Lässt es so jemanden herein, den der Entfernende nicht kannte, zählt das nicht; die Admins werden neu gefragt. Das kann auch eine ehrliche Bestätigung treffen, die zur selben Zeit unterwegs war.
- **Offen:** wie das entfernte Gerät sicher aus den alten Netzen ausgesperrt wird.

### Für alle löschen

Entschieden am 30.12.2026:

| Was | Wer |
|---|---|
| Ein Foto oder Video | wer es hineingelegt hat, oder ein Admin |
| Ein Album | wer es erstellt hat, oder ein Admin |

- **Haupt-Admin** ist, wer die Familie gegründet hat. Er kann weitere Admins festlegen (siehe «Admins»).
- Die Regeln im Netz prüfen das, nicht nur die Oberfläche.
- **Album löschen** (entschieden am 02.01.2027): Die App fragt «Nur das Album» oder «Album und meine Bilder». Fremde Bilder bleiben immer, in der Zeitleiste. Eigene liegen 30 Tage im Papierkorb, das Album selbst kommt nicht zurück. Was Admins mit 0.1.5 und älter gelöscht haben, bleibt samt Papierkorb gültig.
- Ein einzelnes Bild wird überall ausgeblendet, sein Platz bleibt belegt. Frei wird er derzeit nicht mehr, weil beim Löschen eines Albums fremde Bilder bleiben. Auch neue Mitglieder laden die ausgeblendeten Bilder verschlüsselt mit.
- **Papierkorb für Bilder** (gewünscht am 02.01.2027): Gelöschte Bilder lassen sich 30 Tage lang zurückholen, mit allen Kommentaren, von denen, die sie löschen dürfen: wer sie hineingelegt hat und die Admins. Zusammen Gelöschtes kommt zusammen zurück.
- **Ordnen dürfen alle Mitglieder** (entschieden am 30.12.2026), auch Bilder von anderen. Verschieben ist kein Löschen: Im alten Album verschwindet ein Bild erst, wenn es im neuen wirklich da ist. Das prüft jedes Gerät selbst.
- **Offen (Technik):** Beim Verschieben wird ein Bild neu abgelegt. Wer es ursprünglich hineingelegt und wer kommentiert hat, muss dabei nachweisbar erhalten bleiben.
- Nach einer Neuinstallation ohne anderes eigenes Gerät gilt man als neue Person; die alten Bilder kann dann nur noch ein Admin löschen.

### Geräte und Umzug

Gewünscht am 30.12.2026. **Eine Person kann mehrere Geräte haben.** Name, Rolle und Rechte an den eigenen Bildern gehören der Person, nicht dem Gerät.

**Gerät hinzufügen** (Einstellungen → Deine Geräte):

1. Das vorhandene Gerät zeigt einen einmaligen QR-Code. Dafür braucht es keine Sperre (01.01.2027): Der Code allein öffnet nichts. Er gilt **10 Minuten** (entschieden am 01.01.2027).
2. Das neue Gerät tippt auf «Beitreten» und scannt ihn. Die App erkennt selbst, dass es kein neues Mitglied ist.
3. Auf den vorhandenen Geräten der Person springt die Frage auf: «Dein neues Gerät?» Erst nach dem Ja, mit Fingerabdruck oder Gerätesperre, kommt es hinein. Kein anderer kann das beantworten, auch kein Admin.
4. Das vorhandene Gerät verpackt die Familienschlüssel für das neue. Im QR-Code steht kein Familienschlüssel.
5. Die Familie sieht eine Karte: «Mama hat ein neues Gerät.»

**Was einer Person gehört, ist auf allen ihren Geräten** (gewünscht am 02.01.2027):

- **Familien und Gruppen** kommen von selbst auf jedes eigene Gerät, auch spätere. Gefragt wird nur beim ersten Mal. Mindestens eines der anderen Geräte muss dafür einmal gleichzeitig laufen.
- **Gesehen ist gesehen:** neue Bilder, Kommentare, Karten und Mitteilungen.
- **Gerät abmelden** gilt in allen Familien, die beide Geräte teilen. Wer es neu bestätigt, bekommt alles wieder.
- **Nur auf diesem Gerät** bleiben Verlassen, «Vom Handy nehmen», Farben und Einstellungen. Was man hier wegnimmt, kommt hier nicht von selbst zurück.
- Die Geräte reden darüber im Familien-Netz, verschlüsselt nur füreinander. Die Länge verrät nicht, wie viele Gruppen jemand hat. Die Einladung ist an das eine Gerät gebunden; andere Mitglieder können sie nicht benutzen.

**Umzug:** derselbe Weg. Hat das neue Handy alles, fragt die App: «Altes Handy abmelden?» Vorher geht es nicht, damit kein Bild verloren geht. Abmelden löscht das Album auf dem alten Handy.

- Jedes Gerät hat einen eigenen Schlüssel. Er wird nie kopiert, weil Holochain pro Schlüssel nur ein Gerät verträgt.
- Jedes Gerät hält alle Originale und braucht den vollen Platz. Dafür ist ein zweites Gerät zugleich eine zweite Kopie.
- **Gerät verloren, zweites vorhanden:** unter «Deine Geräte» mit Fingerabdruck abmelden. Danach gilt ein neuer Familienschlüssel, wie beim Entfernen. Der Haupt-Admin behält so seine Rolle, ohne die 28 Tage.
- **Einziges Gerät verloren:** neue Einladung und Bestätigung, wie bisher. Der Haupt-Admin geht den Weg der Übernahme.
- Entfernt jemand eine Person, gilt das für alle ihre Geräte. «Da sein» zählt auf jedem Gerät.
- Tablet: dieselbe Android-App. Linux: gleicher Weg, kommt mit Phase 8; am PC liest die Webcam den Code. Ohne Webcam geht ein Screenshot oder der Text aus «Als Text teilen» unter dem Code.
- **Kein Admin nötig** (entschieden am 30.12.2026): Die Person bestätigt ihr Gerät selbst, die Familie sieht die Karte.
- Meine Annahme: Hat das Handy gar keine Bildschirmsperre, bittet die App, zuerst eine einzurichten. Das gilt überall, wo ein Fingerabdruck verlangt wird.
- **Offen (Technik):** wie die Netzregeln die Kette Person → Gerät in jedem Alben-Netz prüfen, und was gilt, wenn sich zwei Geräte gegenseitig abmelden.

### Sicherheitsaudit vom 01.01.2027

Anlass: Ein eigenes Gerät kam ohne Fingerabdruck und ohne Frage hinein, obwohl es hier anders stand. Darauf wurde jede Zusage dieses Abschnitts mit dem Code verglichen. Selbst geprüft, kein unabhängiges Gutachten.

| Gefunden | Behoben |
|---|---|
| Eigenes Gerät: keine Sperre, kein Ablauf, keine Bestätigung | 10 Minuten, Bestätigung mit Sperre |
| Entferntes Gerät konnte zurückdatiert jemanden hereinlassen, der den neuen Schlüssel bekam | zählt nicht, Regel mit Tests |
| Admin mit vorgestellter Uhr wurde sofort Haupt-Admin | Vordatiertes wartet, bis die Zeit da ist |
| Wer ging, kannte den nächsten Familienschlüssel | wird sofort ersetzt |
| Admin machen, Person entfernen, Gerät abmelden: ohne Sperre | mit Sperre |

In Ordnung: Verschlüsselung und Schlüsselverteilung, Ablage auf Android, keine Sicherung in Googles Cloud, Freigabe an andere Apps, Prüfung von Updates und nachgeladenem Teil, keine Schlüssel im Repository.

Bleibt offen:

- **Linux:** Der Schlüssel liegt als Datei neben den Daten. Wer an die unverschlüsselte Festplatte kommt, liest alles. Die App fragt am PC vor wichtigen Schritten nicht nach einem Kennwort; es zählt die entsperrte Sitzung.
- **Nach dem Entfernen zählt nur, was vorher bekannt war** (01.01.2027). Die Zeit eines Eintrags nennt sein Verfasser selbst. Darum schreibt das Entfernen auf, welche Änderungen man von der Person kannte; andere Geräte ergänzen, was sie vorher schon hatten. Bilder und Kommentare bleiben immer.
- **Unterschriften** (01.01.2027): Jedes Gerät unterschreibt seinen Platz in einem Album, seine Bilder, Kommentare und Reaktionen. So kann beim Verschieben niemand etwas unter fremdem Namen ablegen.
- **Fremde oder mehrere Bilder für alle löschen, die Familie verlassen oder hier löschen:** mit Sperre (01.01.2027). Hat das Handy keine, geht es ohne.
- **App sperren** (entschieden am 01.01.2027, standardmässig aus): Einstellung auf Android. Die App öffnet dann nur mit Fingerabdruck oder Gerätesperre, bei jedem Öffnen; nur wer aus der App heraus ein Bild aussucht, kommt ohne zurück. Mitteilungen und die Übersicht der offenen Apps zeigen nichts mehr. Ein- und Ausschalten braucht die Sperre. Linux bietet Flatpaks dafür nichts an.
- Die Sperre ist eine Frage der App, keine Regel im Netz. Gegen ein aufgebrochenes Gerät hilft sie nicht.
- Ein Admin mit falscher Uhr kann ein Album so löschen, dass der Papierkorb kürzer ist oder entfällt.
- **Bekannte Lücken in Bibliotheken** (931 mit osv.dev verglichen): Alle hängen an Holochain und lassen sich nicht einzeln heben. `quinn` steht nur in der Liste und wird nicht aufgerufen, `zip` braucht nur das Bauen. Übrig sind `libsqlite3-sys`, `lru`, `memmap2` und `ruzstd`, bei denen wir keinen Weg von aussen gesehen, es aber nicht bewiesen haben. Bei jeder Version neu prüfen.

**Damit es nicht wieder vorkommt:** Eine Zusage in diesem Abschnitt gilt erst als gebaut, wenn ein Test sie bricht, sobald sie fehlt. Ausgenommen sind Fragen der Oberfläche; die werden am Gerät geprüft.

### Profilbilder

Gewünscht am 01.01.2027. Wer will, wählt ein Bild von sich: auf der Seite mit dem Namen beim Gründen und Beitreten (keine eigene Seite, keine Pflicht) oder später unter «Name und Bild». Es füllt die Form, die jede Person ohnehin hat; ohne Bild bleibt der Anfangsbuchstabe.

- Genommen wird die Mitte des Bildes, 384 × 384, höchstens 100 kB, ohne Angaben der Kamera wie den Ort. Das Original bleibt, wo es ist.
- Es reist verschlüsselt im Familien-Netz wie der Name und ist in allen Familien und Gruppen gleich (entschieden am 02.01.2027): Die letzte Wahl gilt, auf welchem Gerät und in welcher Familie sie auch getroffen wurde. Der Name bleibt je Familie.
- Wer beitritt, gibt es erst frei, wenn er bestätigt ist. Bis dahin liegt es nur auf seinem Gerät.
- Frühere Bilder bleiben verschlüsselt im Netz liegen, wie alles; gezeigt wird nur das letzte.

### Admins

Entschieden am 30.12.2026:

| | Haupt-Admin | weitere Admins |
|---|---|---|
| Neue Personen bestätigen | ja | ja |
| Für alle löschen | ja | ja |
| Admins festlegen und zurücknehmen | ja | nein |
| Von Mitgliedern entfernbar | nein | nein |
| Haupt-Rolle übergeben | ja | nein |

- Festlegen: **Familie**, lange auf eine Person, «Zum Admin machen».
- Nur der Haupt-Admin verwaltet Admins (entschieden am 30.12.2026). So kann ein neuer Admin die anderen nicht aussperren.
- Verliert ein weiterer Admin das Handy, nimmt der Haupt-Admin die Rolle zurück und entfernt das Gerät.
- **Handy des Haupt-Admins verloren** (entschieden am 30.12.2026): Ein anderer Admin übernimmt.
  1. War der Haupt-Admin **21 Tage** nicht da, kann ein Admin mit Fingerabdruck die Übernahme beantragen. Vorher gibt es den Knopf nicht.
  2. **7 Tage** später wird sie wirksam, also frühestens nach 28 Tagen.
  3. Der Haupt-Admin kann bis dahin mit Fingerabdruck abbrechen. Die App nur zu öffnen genügt dafür nicht. Er bekommt dazu eine Mitteilung.
  4. Danach ist das alte Gerät ein gewöhnliches Mitglied und kann entfernt werden.
  - «Da sein» heisst: die App **selbst geöffnet** haben. Abgleich im Hintergrund zählt nicht, sonst würde ein gestohlenes Handy am Ladekabel die Übernahme für immer verhindern. Wer das gestohlene Handy entsperren kann, verhindert sie trotzdem.
  - Ohne zweiten Admin gibt es keine Übernahme. Die App erinnert nach dem Gründen: «Mach eine zweite Person zum Admin.»
  - **Ohne gemeinsame Uhr** können die Netzregeln nicht sicher prüfen, dass wirklich 21 Tage still waren. Gelöst und getestet: Jedes Gerät prüft selbst und verwirft den Antrag, wenn ein Lebenszeichen zeigt, dass es beim Antrag noch keine 21 Tage waren.
- Ein gelöschtes Album liegt **30 Tage im Papierkorb**; Admins können es zurückholen. Erst dann wird der Platz frei.

## 8. Abgleich

- Bei offener App immer. Im Hintergrund am Ladegerät bis 9 Minuten am Stück, ohne Ladegerät nur ein kurzer Blick von 2,5 Minuten für Kommentare und Anfragen, beides etwa alle 15 Minuten und im WLAN. Mobile Daten nur mit Erlaubnis.
- **Grenze:** Ohne Server, der etwas aufbewahrt, kommt ein Kommentar erst an, wenn beide Handys zur gleichen Zeit wach sind. Hat die Schreiberin die App sofort geschlossen, kann das Stunden dauern. Abhilfe ist ein Gerät, das immer an ist (Phase 8).
- Android erlaubt dieser Art Hintergrunddienst seit Version 15 nur 6 Stunden pro Tag.
- Zwei Geräte müssen gleichzeitig erreichbar sein. Darum holt ein Gerät von **allen**, die ein Bild schon haben, nicht nur von der Urheberin.
- Reihenfolge: Verzeichnis, Vorschauen, sichtbare Originale, Rest von neu nach alt.
- Geht keine direkte Verbindung, leitet ein Relay weiter. Für 20 GB muss das mit dem Betreiber abgesprochen oder selbst betrieben sein. **Geklärt:** Ganze Alben lassen sich zurückhalten, einzelne Originale nicht. **Offen** bleibt das Ordnen. Daran hängen vier Versprechen: mobile Daten aus, Anhalten bei vollem Speicher, sichtbare Bilder zuerst, Fortschritt in Prozent. Gemessen: Ein Album, dem das Gerät nicht beitritt, lädt auch nichts. Pro Album geht Zurückhalten also; **innerhalb** eines Albums ist es noch offen.
- Vermittlungsserver (entschieden am 01.01.2027): öffentliche Server ohne Anfrage, solange das Projekt klein ist. Eingetragen sind die von Volla (`relay2.volla.tech`, `iroh-relay.volla.tech`). Sie versprechen nichts: Fallen sie aus oder drosseln sie, finden sich die Handys nicht, bis eine neue Version andere nennt. Die von iroh und Holochain sind ausdrücklich nur zum Testen gedacht.
  - Alle in einer Familie brauchen **denselben** Server. Ein Wechsel geht darum nur über ein Update für alle. **Offen:** zwei Server gleichzeitig, damit ein Wechsel niemanden abhängt.
  - Ein eigener Server wird nötig, wenn viele Familien mitmachen oder ganze Alben über das Relay statt direkt laufen.

## 9. Updates ohne Datenverlust

Regel: **Kein Update darf ein Foto kosten.** Mit allem in Holochain ist das die schwierigste Stelle: Von 0.6 auf 0.7 lassen sich keine Daten übernehmen.

- Solange sich nur Oberfläche oder Kern ändern, bleibt die .happ gleich und nichts passiert.
- Steht ein Holochain-Sprung an, kommt zuerst eine **Brückenversion** mit dem alten Holochain. Sie schreibt alle Originale verschlüsselt als Dateien heraus, dazu Verzeichnis, Texte, Kommentare, Mitglieder und Rollen. Erst danach wechselt die App und legt sie neu ab.
- **Offen:** wer was neu ablegt, damit nicht jedes Handy dasselbe Bild einträgt und die Urheber erhalten bleiben. Alte und neue Version verstehen sich nicht; die Familie wechselt also gemeinsam, das automatische Update darf nicht einzeln vorpreschen.
- Dafür braucht es **vorübergehend noch einmal so viel freien Platz**. Die App sagt das vorher.
- Die neue Version verweigert den Wechsel, solange nicht alles herausgeschrieben ist.
- Ein Test spielt den Umzug mit echten Datenmengen durch, bevor etwas erscheint.
- Das geschieht von selbst beim Update. Es gibt dafür keinen Knopf.

### Automatisches Update

Gewünscht am 30.12.2026. Schalter in den Einstellungen, an.

- Die App lädt neue Versionen selbst, im WLAN (oder auch mobil, wenn dort erlaubt), und installiert sie.
- Android nimmt nur eine Version mit derselben Signatur an. Beim ersten Mal fragt Android nach der Erlaubnis; danach geht es ab Android 12 ohne Rückfrage. Im Emulator (Android 17) ausprobiert: erstes Update nach der Erlaubnis, das nächste still im Hintergrund. Nie, während jemand die App offen hat.
- **Quelle** (entschieden am 30.12.2026): Updates kommen von dort, woher die App kommt. Aus einem Laden installiert, aktualisiert der Laden und der Schalter fällt weg. Als APK allein installiert, holt die App neue Versionen von den **GitHub-Releases**.
- Die App fragt Android, wer sie installiert hat: ein bekannter Laden, sonst GitHub.
- **Metadaten** (gewünscht am 02.01.2027, ab 0.1.2): Die Familie bekommt alles, was im Original steht, auch den Aufnahmeort. Android fragt dafür in der Fotoauswahl selbst (ab 17.1; davor nimmt es den Ort immer heraus). Beim Teilen aus der Galerie fehlt er, denn die Erlaubnis dafür sieht aus wie Zugriff auf alle Fotos; das wollte der Nutzer nicht, ebenso keine Dateiauswahl. Fehlt das Datum im Bild, gilt der Tag im Dateinamen, dann der der Datei.
- Bricht das Netz ab, lädt die App dort weiter, wo sie aufgehört hat (ab 0.1.1, auch beim ersten Start).
- **Linux** (gewünscht am 02.01.2027, ab 0.1.1): eine eigene, signierte Flatpak-Quelle auf GitHub Pages (Zweig `gh-pages`, nur die Update-Dateien). Wer die Datei von GitHub installiert, hat die Quelle gleich dabei; «Software» oder `flatpak update` bringt neue Versionen. Wer 0.1.0 hat, entfernt es einmal ohne die App-Daten und installiert 0.1.1; darüber installiert bliebe die Prüfung der Signatur aus. Der Schlüssel liegt ausserhalb des Projekts und als GitHub-Secret.
- Die Play-Fassung wird ohne das Recht zum Installieren gebaut, Play erlaubt kein eigenes Update.
- Alle Fassungen brauchen **dieselbe Signatur**. Sonst geht ein Wechsel der Quelle nur mit Neuinstallieren, und das löscht Album und Schlüssel auf dem Handy. F-Droid signiert normalerweise selbst; vor einer Veröffentlichung dort klären.
- Ein grosser Holochain-Sprung darf nie übersprungen werden: Die App geht erst auf die Brückenversion und danach weiter.

## 10. Ränder

| Fall | Verhalten |
|---|---|
| Leeres Album | «Noch leer», dazu «Bilder hineinlegen» und «Einladen» |
| Kein Netz | Alles Vorhandene bedienbar; ein Hinweis sagt, wie viele Bilder warten |
| Speicher fast voll | Alben warten ganz, auch ihre Vorschauen, ein Hinweis mit Zahl und «Platz ansehen» |
| App beendet, Neustart | Übertragung setzt fort |
| Neuinstallation | Vom eigenen zweiten Gerät hinzufügen, sonst neue Einladung und Bestätigung |
| Neues Handy | Umzug per QR-Code, altes erst abmelden, wenn alles da ist |
| Entfernen, Löschen, Vom Handy nehmen | Immer mit Rückfrage, die die Folge in einem Satz nennt |
| Beschädigte Datei | Prüfsumme schlägt an, neu holen |
| Uhr falsch | Zeitleiste nutzt die Aufnahmezeit des Bildes, sonst den Zeitpunkt des Hinzufügens |
| Kaputtes oder riesiges Bild | Verständliche Meldung, kein Absturz |
| HEIC, Bewegtfotos | Original bleibt unangetastet; HEIC wird angezeigt, vom Bewegtfoto das Standbild |

## 11. Ziele zum Messen

| Was | Ziel |
|---|---|
| Start bis zur Zeitleiste | unter 1 s |
| Blättern | ohne ausgelassene Bilder |
| Original öffnen (lokal) | unter 0,3 s |
| 500 Originale im selben WLAN | unter 10 Minuten |
| Akku im Leerlauf | unter 2 % pro Tag |

## 12. Galerie: ReFra

[ReFra](https://github.com/IacobIonut01/Gallery) (Apache-2.0) ist eine ganze Galerie für die Fotos des Handys. Nicht forken: Sie ist Vorlage für Raster und Betrachter; einzelne Teile wie die Gesten (rund 1200 Zeilen) übernehmen wir mit Quellenangabe.

## 13. Phasen

Jede Phase endet mit etwas, das du in der Hand prüfen kannst.

| Phase | Inhalt | Fertig, wenn |
|---|---|---|
| 0 Nachweise | Wegwerf-Code: eingebetteter Dienst 0.7.3, 500 Originale und 10 Videos in Stücken, 1 gegen 30 Netze, ein Video verschlüsselt abspielen, ein Netz lokal löschen und neu laden, Originale zurückhalten | Zahlen zu Dauer, Akku, Speicher liegen vor und du weisst, was möglich ist |
| 1 Gestaltung | Bildschirme als Bilder | Gewählt am 30.12.2026 |
| 2 Kern | Schlüssel, Verschlüsselung, Zomes, Index | Tests grün, erste feste .happ. **Begonnen am 31.12.2026** in `core/`: Originale verschlüsseln und zerteilen, Zeitleiste ordnen |
| 3 Teilen | Gründen, einladen, bestätigen, hineinlegen, Zeitleiste, Betrachter | Zwei Handys teilen eine echte Reise |
| 4 Alben | Reiseblöcke, Alben, Vorschlag, Suche, Neu dabei, Texte, Kommentare, Löschen, Vom Handy nehmen, Export | Du nutzt es mit deinen Bildern |
| 5 Ränder | Alles aus Abschnitt 10, Entfernen, Admins, Geräte und Umzug, Übernahme, Mitteilungen, Einstellungen, TalkBack | Jeder Rand ist nachgestellt |
| 6 Veröffentlichung | Signiert, GitHub, Zapstore, automatisches Update | Installation von aussen klappt |
| 7 Volla Cloud | Verbinden, Umzug Album für Album, eigenen Teil löschen | Ein Volla-Handy wechselt ohne Verlust und sieht alle anderen |
| 8 Linux | Derselbe Kern, gleiche Funktionen, als Heimgerät, das immer an ist | — |

*Haltepunkt in Phase 0:* Kommen 500 Originale nicht zuverlässig an oder wird die Datenbank zu gross, lege ich dir die Zahlen vor und wir entscheiden neu, bevor eine Oberfläche entsteht.

*Gewünscht am 31.12.2026:* Was nicht von Holochain abhängt, beginnt schon während Phase 0: der Kern und die Oberfläche mit Beispielbildern hinter der Schnittstelle `Node`. Zomes, Netze und Übertragung warten auf die Zahlen von Android.

Stand der Oberfläche (31.12.2026, Bild `design/app-zeitleiste.png`): Zeitleiste, Alben, Album und Betrachter mit gezeichneten Beispielbildern, durchgehend Material 3 Expressive (federnde Bewegung, Bilder fliegen aus der Kachel in den Betrachter und zurück, Formen geben unter dem Finger nach, kräftige Titel, Wellenring beim Laden). Hell und dunkel, Hoch- und Querformat, Deutsch und Englisch. Im Emulator bedient, auf keinem echten Handy. Noch zu tun:

- **Familie ist gebaut** (Bild `design/app-familie.png`, erfundene Personen): Mitglieder mit Stand, Einladen mit QR-Code, Anfragen bestätigen oder ablehnen, Admins festlegen, entfernen. Die Regeln haben Tests. Bestätigt wird mit Androids Gerätesperre; ohne eingerichtete Sperre geht es nicht.
- Anders als gezeichnet: Eine Anfrage steht als Karte oben auf der Seite statt als Fenster davor, und eine Person öffnet man mit kurzem Antippen statt lange drücken.
- **QR-Code** (gewünscht am 31.12.2026): Material-You-Farben, runde Punkte, Tropfen in den Ecken, in der Mitte die Form der einladenden Person. Immer dunkel auf hell, weil viele Kameras hell auf dunkel nicht lesen. Inhalt in Base45, Fehlerkorrektur Q. Unter GNOME sieht der Code gleich aus, in der Akzentfarbe. Der frühere Leser am PC (rqrr) scheiterte an den runden Punkten, der neue (rxing) liest Screenshots, auch verkleinert, im Dunkelmodus und abgedunkelt. Die Seite öffnet voll hell; darunter steht ein eigener Helligkeitsregler, weil ein sehr helles Handy eine Webcam blendet und Android 17 seinen Regler solange sperrt.
- Auf einem echten Handy: Ist die Bewegung flüssig? Zurück-Wischen mit Vorschau ist gebaut, aber nicht mit dem Finger geprüft.
- Der App-Name im System (`ch.familyalbum`) ist vorläufig und muss vor der ersten Veröffentlichung feststehen.

### Stand am 01.01.2027 (hier weitermachen)

Die Phasen 2 bis 5 sind gebaut. Zwei Emulatoren (Android 17) teilen ein Album über einen Server auf dem PC **und über die öffentlichen Server von Volla**: gründen, beitreten, drei Bilder zu 14 MB in gut einer Minute.

- **Ausprobiert im Emulator:** mehrere Familien, Pop-up bei Anfragen, Fotos und Video, Alben, Texte, Suche, Kommentare mit Antworten, Bearbeiten und Emojis, Mitteilung bei Kommentaren, Live-Mitteilung auf beiden Seiten, Pille, «Angekommen bei», Galerie, Export der Originale und Teilen hinein und hinaus (die Dateien sind Byte für Byte das Original), Fotobuch, Löschen und Zurückholen, Admins, zweites Gerät, Entfernen, Zurück-Vorschau, Dunkelmodus, Querformat, automatisches Update mit nachgestelltem GitHub, Nachladen des Holochain-Teils samt falscher Prüfsumme.
- **Nach einem Abbruch** (Lift, Tunnel, überlastetes Gerät) meidet Holochain den anderen bis zu 20 Minuten, auch über einen Neustart hinweg, und vergisst, was gerade unterwegs war. Am 01.01.2027 im Emulator gefunden: Der andere war gut sechs Minuten weg. Unser Teil versucht es jetzt nach 5, 15, 30 und dann alle 60 Sekunden wieder und bietet Unbestätigtes alle 20 Sekunden nochmals an (`reconnect` in `net.rs`). Gemessen nach 45 Sekunden Flugmodus: Das neue Bild war rund 80 Sekunden nach der Wiederverbindung da. **Offen:** schneller, denn jeder vergebliche Versuch kostet 22 Sekunden.
- **Mitteilung im Hintergrund:** kam rund 80 s nach dem Aufwachen der App, auf einem ausgelasteten PC. Android weckt sie etwa alle 15 Minuten.
- **Vorlesefunktion:** Alle Knöpfe auf den elf geprüften Seiten haben einen Namen. Seitentitel sind als Überschriften gekennzeichnet. TalkBack läuft im Emulator und liest die Startseite richtig; ganz bedient hat die App damit noch niemand.
- **Shiftphone** (01.01.2027, im Querformat, über die öffentlichen Server): gründen, einladen, bestätigen, ablehnen, Bilder und ein Album in beide Richtungen mit einem Emulator geteilt. Eine Anfrage kam nach 9 bis 27 Sekunden, ein Bild mit Album nach 31, nach einer Minute ohne Netz nach 63. Nicht geprüft: Kamera, Fingerabdruck, Hintergrund, zwei echte Handys.
- **Verbrauchte Einladung:** Wer mit einer Einladung wartet, die schon jemand benutzt hat, erfährt es und kann eine neue scannen. Die Nummer der Einladung liegt offen in jeder Anfrage, darum geht das ohne Schlüssel.
- **Wieder im Netz:** Android sagt dem Netzteil nicht, wenn sich das Netz ändert. Die App gibt es jetzt weiter (`online`). Gemessen nach einer Minute Flugmodus: Ein neues Bild war nach 27 statt 63 Sekunden da.
- **Viele Bilder:** 400 Bilder zu 1,8 MB (707 MB) im Emulator hineingelegt und ganz auf ein zweites Gerät übertragen, den Linux-Dienst. Der Arbeitsspeicher blieb bei rund 230 MB. Hineinlegen brauchte im ausgelasteten Emulator 2 bis 3 Sekunden je Bild; auf einem Handy ist es nicht gemessen. **Offen:** Wird die App währenddessen ganz beendet, geht der Rest der Auswahl nicht von selbst weiter.
- **Neu in einer grossen Familie** (403 Bilder, das einzige volle Gerät der zweite Apparat eines Mitglieds): Am 01.01.2027 blieb das nach 6 Bildern stehen. Fünf Ursachen, alle behoben, siehe `node/patches/`:
  1. Unsere Begrenzung auf 50 Stücke je Prüfung: Warteten die ersten 50 auf etwas, kamen die anderen nie dran. Wer wartet, stellt sich jetzt hinten an.
  2. Kein Gerät galt als vollständig, darum wurde nichts direkt zugeschickt und niemand gefragt. Unsere Geräte behalten immer alles und sagen das jetzt auch.
  3. Wer ausgeschaltet ist, hielt die Antworten an alle anderen 22 Sekunden lang auf.
  4. Jede Suche nach einem Stück las mehrere ganze Stücke. Gemessen 400-mal schneller mit anderer Tabellenart (eigene Migration; bestehende Daten wandern beim ersten Öffnen mit).
  5. «database is locked» beim Einsortieren.
  Danach auf dem PC: 403 Bilder (rund 700 MB) in gut vier Minuten nach dem Dazulassen, Arbeitsspeicher höchstens 330 MB (vorher 920 MB; `MALLOC_ARENA_MAX=2`). Den Holochain-Leuten melden (2 bis 5).
- **Abbrechen und denselben Code nochmals scannen** konnte mit «no such table: Action» scheitern, ohne dass die App etwas sagte: Eine eintreffende Nachricht öffnete den Bereich, während Holochain ihn löschte. Behoben (`purge_dna_resources`), Test `joining_again_and_again`. Auch melden.
- **Viele Geräte ausgeschaltet:** Wer beitrat, blieb manchmal minutenlang ohne Album. Drei Ursachen, alle behoben: Der Ausweis eines Mitglieds wurde aus dem Netz geholt, auch wenn er schon hier lag (`must_get_valid_record`); ein einziges fehlendes Stück hielt die ganze Prüfung auf, bis ein ausgeschaltetes Gerät nicht antwortete; die Wartezeit von 10 Sekunden liess sich nicht wecken. Geprüft mit rund 35 ausgeschalteten Geräten: 8 von 8 Beitritten, 26 bis 42 Sekunden bis zu den ersten Bildern, der Rest davon ist Datenmenge. Auch melden.
- **Bei einer neuen Holochain-Version:** `node/patches/` prüfen. Die Migration in `holochain_data` ist unsere eigene; kommt dort eine mit gleicher Aufgabe, müssen sich beide vertragen.
- **Kaltstart:** Holochain brauchte im Emulator 12,5 Sekunden, weil es zweimal einen Passwortschutz mit 256 MB rechnete. Unser Schlüssel ist zufällig und braucht das nicht, siehe `node/patches/`. Jetzt sind es 2,4 Sekunden mit 400 Bildern. **Offen:** Der Rest ist das Verzeichnis, das Holochain je Album beim Start aufbaut (1,6 Sekunden für 2841 Einträge); es wächst mit der Zahl der Bilder. Ausweg wäre, die Übersicht aus unserem eigenen Speicher zu zeigen, bevor Holochain bereit ist.
- **HEIC und Bewegtfotos:** Beide gehen hinein und kommen auf dem zweiten Gerät an. HEIC zeigt Android selbst, auf Linux der Bildlader von GNOME. Vom Bewegtfoto sieht man das Standbild, der Film bleibt im Original erhalten.
- **Falsche Uhr:** Im Emulator ging die Uhr gut drei Minuten nach; der Vermittlungsserver wies ihn ab (Antwort 500), und die anderen fanden ihn nicht mehr. Mit richtiger Uhr ging es sofort. **Offen:** ein Hinweis in der App.
- **Übernahme bei falscher Uhr:** Wer seine Uhr vorstellt, kann eine Übernahme beantragen; sie fällt weg, sobald der Haupt-Admin die App öffnet (getestet).
- **Linux:** Der Dienst ist beigetreten, hat 400 Bilder geholt und bekommt Neues. Die App für GNOME zeigt Übersicht, Bild, Alben und Familie. Gebaut sind auch Kommentare, neue Alben, Mitteilungen und das Weiterlaufen im Hintergrund, Kommentar und neues Album sind von Hand geprüft, auch HEIC im installierten Flatpak; Mitteilungen und das schmale Fenster noch nicht. Eine Einladung wurde vom Bildschirmfoto des Codes gelesen und im Fenster bestätigt. Seit dem 01.01.2027 kann sie auch Videos, Texte zu Tagen und Alben, Suche, mehrere Familien und die Verwaltung der Leute.
- **Zurückhalten** (`Hold.kt`): Alben warten bei fast vollem Speicher (unter 1,5 GB) und im Hintergrund über mobile Daten. Nur am PC geprüft. Braucht eine Zeile in Holochain, siehe `node/patches/`.
- **Nicht geprüft:** Übernahme nach 21 + 7 Tagen in der App (die Regeln sind getestet), Akku, viele Bilder auf Android, echte mobile Verbindung. Das Update vom echten GitHub (0.1.0 auf 0.1.1) ging am 02.01.2027 im Emulator und mit Flatpak.
- **Selber testen:** in `node/` `cargo run --example server`, dann je Emulator `adb reverse tcp:5000 tcp:5000` und `adb shell setprop debug.familyalbum http://127.0.0.1:5000` (oder `volla`). Beitreten ohne Kamera über `app/app/src/debug/.../Test.kt`. `:app:assembleTrial` baut die schnelle Testfassung, mit `-Psmall` lädt sie den Holochain-Teil nach. `release.sh` baut alles für eine Veröffentlichung.

### Phase 0: Zwischenstand vom 31.12.2026

Nur am PC gemessen: Holochain 0.7.3, beide Knoten in einem Programm auf demselben Rechner, also ohne WLAN. Arbeitsspeicher gilt für beide zusammen. Meist nur ein Lauf je Wert. Code in `phase0/`.

| Prüfung | Ergebnis |
|---|---|
| 500 Originale (2 GB), kleine Abgleichrunden | vollständig in 5 min 43 s, aber **14,5 GB** Arbeitsspeicher |
| dasselbe mit gesenkter Grenze in Holochain | vollständig in 6 min 44 s, **2,1 GB** |
| 100 Originale, Werkseinstellung | 3 min 47 s, 4,1 GB |
| 100 Originale, kleine Abgleichrunden | 55 s, 1,1 GB |
| 10 Videos zu 130 MB | vollständig in 2 min 39 s, 2,8 GB (ohne gesenkte Grenze) |
| Original lokal öffnen | meist 0,14–0,19 s, einzelne bis 0,28 s |
| Platz in der Datenbank | rund 5 % mehr als die Dateien |
| Album vom Gerät nehmen | 100 MB in 0,04 s frei |
| 10 Pakete zu 50 Originalen, je ein Netz | **unzuverlässig:** 3 der ersten 7 kamen in 4 min gar nicht an |
| kleine Netze nacheinander beitreten, Werkseinstellung | 3 von 8 blieben hängen (25 s gewartet) |
| dasselbe, Suche nach Geräten alle 5 s | **30 von 30** da, in 1–26 s (bis 60 s gewartet) |

- **Ursache des Speicherbedarfs:** Holochain lädt beim Prüfen bis zu 10 000 Einträge auf einmal, bei uns zu je 1 MB. Unsere Änderung senkt das auf 50.
- **Kleine Abgleichrunden:** 20 statt 100 MB, alle 2 s statt 2 min. Bei Volla Cloud bestimmt Volla diese Werte.
- **Warum Album-Netze hängen blieben:** Ein Gerät verwirft still alles von Unbekannten. Wer einem Album neu beitritt, wird erst bekannt, wenn die anderen beim Vermittlungsserver nachfragen, und das tun sie immer seltener, bis alle 5 min. Häufiger fragen löst es. **Offen:** Mit 30 Alben alle 5 s zu fragen, kostet Akku und belastet den Server; besser nur kurz nach einem Beitritt.
- **Versionen festhalten:** Mit iroh 1.7.0 kam keine Verbindung zustande («signature invalid»), mit 1.5.0 schon.
- **Noch offen:** Android und Akku, Video verschlüsselt abspielen, Zurückhalten innerhalb eines Albums, Wechsel zu Volla Cloud.

### Arbeitsweise

- Eigenes Repository, nie direkt auf `main`: Branch, Pull Request, grüne Tests, dann zusammenführen.
- Code und Commits englisch, wir reden deutsch.
- `cargo fmt`, `clippy`, `cargo test`, Android-Lint, Unit-Tests; Test-App neben der echten.
- Zwei echte Geräte. Ungeprüftes heisst «ungetestet».
- Feste Versionen, nachbaubarer Release, Änderungsliste in einfacher Sprache.

## 14. Risiken

| Risiko | Gegenmittel |
|---|---|
| Holochain ist jung und bricht zwischen Versionen | Brückenversion, Sicherung aller Fotos, Umzug testen |
| Volla-Dienst bleibt auf 0.6 | Der eigene Teil hängt nicht daran |
| Arbeitsspeicher läuft beim Empfangen voll | Eigener Teil: gesenkte Grenze (gemessen). Volla Cloud: ungelöst, Volla die Zahlen zeigen |
| Eigene Änderung an Holochain muss bei jeder Version mit | Klein halten und Holochain als Verbesserung anbieten |
| Speicher der Familie reicht nicht | Vorher anzeigen; «Vom Handy nehmen» |
| Handys selten gleichzeitig wach | Von allen Mitgliedern holen; Linux-Heimgerät |
| Lizenzen: unsere App steht unter GPL-3.0, Holochain unter CAL-1.0 | Die GPL verlangt dafür eine Ausnahme. Als einzige Urheber erlauben wir das Verbinden mit Holochain ausdrücklich (`README.md`). Eine amtliche Aussage zur Verträglichkeit habe ich nicht gefunden. Fremder GPL-Code darf nicht hinein, solange er diese Ausnahme nicht hat |

## 15. Entschieden und offen

| Frage | Stand |
|---|---|
| Name | **Leporello** (01.01.2027), nach dem gefalteten Album. Im Netz keine App mit diesem Namen gefunden; in TMview (Klassen 9 und 42, abgefragt am 01.01.2027) sind drei Marken mit diesem Wort eingetragen, in Deutschland keine: Schweiz 02936/2021 Bonebridge AG (10, 42, 44; 42 umfasst auch Software), Benelux 1035234 Leporello Uitgevers (9, 35, 41), Italien eine Wortfolge für einen Künstlerkatalog (9, 35). Ein Urteil dazu kann nur eine Fachperson geben. «Family Album» fiel weg, weil es «FamilyAlbum» schon gibt |
| Kennung der App | `io.github.amadeus_shift.leporello`, endgültig ab der ersten Veröffentlichung |
| Lizenz | **GPL-3.0** mit Ausnahme für Holochain |
| Signatur | Schlüssel liegt ausserhalb des Projekts und als GitHub-Secret. Ohne Kopie davon sind keine Updates mehr möglich |
| Server | öffentliche, siehe Abschnitt 8 |
| Erste Veröffentlichung | 0.1.0 auf GitHub, entschieden am 02.01.2027; die Liste unten ist noch offen |

### Was noch nicht geprüft ist

1. Zwei echte Handys teilen ein Album über die echten Server, mit Kamera und Fingerabdruck.
2. Viele Bilder auf einem Handy: Speicher, Ruckeln, Akku. Bisher nur am PC gemessen.
3. Originale exportieren und Teilen aus anderen Apps am Gerät.
4. Vorlesefunktion (TalkBack) auf allen Seiten.
5. Rätoromanische Texte von jemandem lesen lassen, der die Sprache spricht.
6. Die eingetragene Schweizer Marke «Leporello» beurteilen lassen, siehe Name.

### Was danach kommt

- **Volla Cloud** (Phase 7): Vollas veröffentlichter Dienst steht auf Holochain 0.6.1. Bis es einen mit 0.7 gibt, lässt sich weder verbinden noch testen; die Zeile in den Einstellungen käme ins Leere und fehlt darum.
- **Brückenversion** (Abschnitt 9): nötig vor dem ersten Holochain-Sprung, der alte Daten nicht übernimmt. Davor darf kein solcher Sprung erscheinen.
- **Reihenfolge innerhalb eines Albums** (sichtbare Bilder zuerst): Holochain kann das nicht, offen.
- **Entferntes Gerät aus alten Netzen aussperren:** offen. Neues liest es nicht, Altes hat es ohnehin.
- **Linux** (Phase 8), zwei Teile über demselben Kern:
  - **Dienst ohne Fenster**, der immer läuft und alles weitergibt. Erste Fassung in `node/src/bin/leporello.rs`.
  - **App für GNOME** (entschieden am 01.01.2027): GTK 4 und die neuste libadwaita, streng nach den GNOME-Richtlinien. Bedienelemente, Farben und Schrift von GNOME, kein Material. Sie kommt als Flatpak mit der Laufzeit GNOME 51, weil ältere Systeme keine aktuelle libadwaita haben. In Rust, damit sie den Kern direkt benutzt.
