# GitHub Issues

Verwende `gh` für Aufgaben und Spezifikationen. Prüfe vor dem ersten Anlegen
pro Sitzung mit `gh repo view --json nameWithOwner`, dass das Ziel
`tizian-bitschi/spotify-chart-race` ist. Frage bei Abweichungen nach.

## Aufgaben verwalten

- Anlegen mit `gh issue create --title "..." --body "..."`.
- Lesen mit `gh issue view <n> --json number,title,body,labels,comments`.
- Auflisten mit `gh issue list --state open`, bei Bedarf mit `--label`.
- Labels mit `gh issue edit <n> --add-label "..."` oder `--remove-label "..."` ändern.
- Erst mit `gh issue comment <n> --body "..."` begründen, dann mit `gh issue close <n>` schließen.

## Teilaufgaben und Abhängigkeiten

Verknüpfe Teilaufgaben mit `gh issue edit <parent> --add-sub-issue <child>`.
Erfasse Abhängigkeiten mit `gh issue edit <child> --add-blocked-by <blocker>`.
Fehlt die jeweilige GitHub-Funktion, beginne die Beschreibung mit
`Part of #<parent>` oder `Blocked by: #<n>`. Eine Aufgabe ist frei,
sobald alle blockierenden Issues geschlossen sind.

## Pull Requests

**PRs as a request surface: no.**

Externe Pull Requests bleiben außerhalb der Triage.

## Wayfinder

Verwende ein Issue mit `wayfinder:map` für die Übersicht. Verknüpfe
Teilaufgaben und kennzeichne sie mit `wayfinder:research`, `wayfinder:prototype`,
`wayfinder:grilling` oder `wayfinder:task`. Wähle in der Reihenfolge der Übersicht
die erste offene, freie und unzugewiesene Aufgabe. Weise sie dir mit
`gh issue edit <n> --add-assignee @me` zu. Kommentiere das Ergebnis,
schließe die Aufgabe und verlinke die Entscheidung unter `## Decisions so far`.
