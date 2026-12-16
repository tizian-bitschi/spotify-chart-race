# Tonspur der Song-Top-10

```powershell
chart-race songs .\Verlauf.zip --media .\media --mode full --step 7 --window 7 --out .\Ausgabe
```

Der Aufruf erzeugt `Ausgabe/full/cues.csv` und bei verfügbaren Aufnahmen `Ausgabe/full/assets/mix.wav`. Die Tabelle enthält Anfang und Ende in Filmsekunden, den ersten Kalendertag, Songdaten, Status und Startposition in der Aufnahme (`source_s`). Halte diese Dateien außerhalb des Repositorys.

- `full` verwendet den gesamten Zeitraum.
- `preview` nimmt die ersten vollen Tage bis höchstens 60 Filmsekunden.
- `years` legt pro Kalenderjahr einen Ordner an. Bei fortlaufender Führung setzt die Aufnahme im Januar an der erreichten Stelle ein.
- `all` kombiniert diese drei Ausgaben. `data` überspringt den Audiomix.

`--step` bestimmt die Filmsekunden je sieben Kalendertage (1 bis 30, Standard 3). Im Beispiel entspricht ein Tag einer Sekunde. Das Wertungsfenster bestimmt unabhängig davon die Rangfolge. [Lokale Medien](media.md) beschreibt Dateinamen und Startpositionen.

FFmpeg muss über den PATH erreichbar sein. Es dekodiert die Aufnahmen und normalisiert die Lautheit auf einen Zielwert von −16 LUFS. Rust mischt die Hörproben in Stereo mit 48 kHz und 16 Bit. Für eine Überblendung nutzt das Programm bis zu 270 ms Reserve auf jeder Seite des Wechsels. Bei zu wenig Reserve blendet es getrennt aus und ein. Die Filmdauer bleibt gleich.

| Status | Bedeutung |
| --- | --- |
| ready | Die Aufnahme deckt den Einsatz bis auf höchstens 50 ms ab. |
| short | Mehr als 50 ms fehlen. Die restliche Zeit bleibt still. |
| missing | Zum Spitzenreiter fehlt die Aufnahme. |
| silence | Der Tagesstand ist leer. Nach der Pause beginnt ein neuer Einsatz an der gewählten Startposition. |

Enthält kein Einsatz Audiodaten, bleibt nur die Tabelle. Der Befehl entfernt dann eine alte `mix.wav` im Zielordner.

Mit `cargo test --locked --test music` prüfst du die CSV und die WAV-Datei anhand künstlicher Hörverläufe und Testtöne.
