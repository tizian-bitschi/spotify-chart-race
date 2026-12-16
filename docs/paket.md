# Windows-Paket lokal prüfen und bauen

In einer frischen Arbeitskopie mit Git, PowerShell ab 7.4, Rust, Node.js mit npm,
Chrome, HyperFrames 0.10.44, FFmpeg, FFprobe und Tesseract mit englischen Sprachdaten im Projektordner starten.

```powershell
pwsh -NoProfile -File scripts/package.ps1
```

Der Lauf installiert die gesperrten npm-Pakete neu und baut die EXE in einem
neuen Verzeichnis unter `target`. Er braucht Netzwerkzugriff für fehlende
Abhängigkeiten. Bei Erfolg schreibt er `target/chart-race.zip` mit genau
`chart-race.exe` und zeigt den SHA-256-Wert des ZIPs. Bei einem Fehler bleibt
ein früheres Paket liegen. Deshalb nur das Ergebnis eines erfolgreichen Laufs
verwenden.

Die Prüfung kontrolliert die Dateinamen und Inhalte der von Git erfassten
und der neuen, nicht ignorierten Dateien. Sie wertet die Lockdateien, den
Cargo-Baum einschließlich Build- und Testabhängigkeiten für alle Zielsysteme,
den installierten npm-Baum und die Konsolenausgaben aus. Für HyperFrames
prüft das Skript die erste Installation im Suchpfad, die der Export findet.
Es prüft deren Laufzeitabhängigkeiten und die Befehle für die Installation
einschließlich der vor- und nachgelagerten Schritte. Entwicklungsabhängigkeiten
fremder Pakete und andere globale Pakete bleiben außerhalb der Prüfung. Die Programme laufen
in den Rust-, Referenz- und Browsertests. Unter `target/audit-…` liegen das
lokale `build.log` mit Pfaden, `processes.log` mit Programmnamen und die
Testdaten. Die Protokolle bleiben lokal. Das Skript setzt `BROWSER_CHANNEL` auf `chrome` und führt den [echten Filmtest](export.md#abnahme) zusätzlich zur normalen Testsuite aus.

Die Prüfung vergleicht den SHA-256-Wert der entpackten EXE mit dem Build und
sucht nach bekannten Importnamen, Laufzeitsymbolen und Archivsignaturen im
Binärinhalt. Vor jedem Lauf prüft sie absichtlich fehlerhafte Eingaben und
ein Testarchiv mit einer verbotenen Signatur. Im positiven Pakettest liegen
anfangs nur die EXE und ein künstliches ZIP in einem neuen Ordner. Mit leerem
`PATH` entstehen die Song- und Artist-Tagesstände. Erst danach vergleicht
Node.js die Dateien mit den Referenzen `songs7` und `overall`.

## Aussagegrenzen

Die Prozessprüfung fragt die laufenden Kindprozesse wiederholt ab.
Sehr kurze Prozesse oder deren Eltern können zwischen zwei Abfragen enden.
Die Signatursuche erkennt keine beliebig umbenannten oder verschlüsselten
Laufzeiten. Ein leeres `PATH` trennt den Test weder vom Netz noch vom
Betriebssystem. Für die Abnahme genügt ein erfolgreicher lokaler Lauf von
`scripts/package.ps1` unter Windows. Er belegt, dass die entpackte EXE
mit leerem `PATH` die erwarteten Tagesstände erzeugt. Ob die ausgeschlossene
Laufzeit auf dem Rechner installiert ist, prüft das Skript nicht.
