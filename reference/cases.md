# Abnahmefälle aus 8b6cee3

Die Kennung nennt Modul, Klasse und Methode. Alle Beispiele sind künstlich. Bei Importen liefert ein lokaler Testdienst die Antworten. Die Toleranzen stehen in der [Anleitung](README.md).

## Gemeinsame Eingaben und Prüfungen

Ein einzelner Buchstabe als Spotify-ID steht für 22 Wiederholungen dieses Buchstabens. Die Tests verwenden ausschließlich lokale Testmedien.

- `test_album_covers` legt für den ersten Song eine lokale MP3 unter dem Songschlüssel an und setzt die Startposition auf 2 s. Die simulierte Antwort für ID a enthält ein Bild, die für ID b keines.
- `test_artist_lines` verwendet im Januar 2023 eine Sekunde je Tag. Linienpunkte und sichtbare Namen liegen zwischen y = 288 und 960.
- `test_export` verwendet für die vier Fälle mit Ton eine 4 s lange Sinusaufnahme und für die Artist-Projekte ein 30-Tage-Fenster.
- `test_export_missing` verwendet First am 1.1.2024 (Artist, 1 min, ID A) und Second am 2.1.2024 (Artist, 2 min, ID B) mit Schritt 14. Ohne Freigabe müssen fehlende oder kurze Aufnahmen vor dem Rendern zum Abbruch mit Hinweis auf Musikeinsaetze.csv führen. Mit `--allow-missing` gelten die in der Tabelle angegebenen Lücken. Die CSV-Zeiten bleiben gleich.
- `test_music` verwendet vom 1. bis 12. Januar 2024 täglich eine Minute Artist / Song und den ansteigenden Testton ab 220 Hz unter `1d3a891bbf5cf055.wav`. Die Artist-Fälle laufen mit ID A und mit ungültiger ID. Jeder Einsatz hat den Schlüssel `1d3a891bbf5cf055`, Status ready und als Spotify-ID A oder ein leeres Feld bei ungültiger ID. Eine Sekunde nach Einsatzbeginn beträgt die Sollfrequenz in Hz 220 + 40 × (Startposition in Sekunden + 1).
- `test_music_selection` verwendet für die zwei Artist-Fälle WAV-Dateien unter den Spotify-IDs der Songs. First und Missing haben ID A, Second und Fallback ID B, Shortest ID C und Rival ID D. Für Missing fehlt die Datei. Die Zeitangaben für Musikeinsätze in der Tabelle sind Sekunden.
- `test_song_links` verwendet die Zeitwertung mit `--mode data --window 7`. Links beginnen mit `https://open.spotify.com/track/` und enden mit der jeweiligen ID.

## Fälle

| Test | Eingabe | Beobachtung | Prüfkriterium |
|---|---|---|---|
| `mp4_check.YearBoundary.test_jahreswechsel` | film.json, Altformat und Testton | Drei MP4-Dateien | Bild- und Tonprüfung laut README |
| `test_album_covers.AlbumCoverTests.test_song_without_track_id_shares_album_cover_in_either_order` | Zwei Songs desselben Albums, nur eine gültige ID, beide Reihenfolgen | JPG je Schlüssel | Beide Dateien enthalten dieselben Bildbytes |
| `test_album_covers.AlbumCoverTests.test_existing_album_cover_avoids_download_and_preserves_other_formats` | Album mit JPEG, PNG und einer Lücke | Lokale Bilder | JPEG füllt Lücke ohne Abruf, PNG bleibt allein und unverändert |
| `test_album_covers.AlbumCoverTests.test_next_song_supplies_cover_and_repeat_import_fills_missing_picture` | Erste ID ohne Bild, zweite mit Bild, dritter Song beim Folgeimport | Drei JPG | Gleiche Bildbytes, kein erneuter Abruf |
| `test_album_covers.AlbumCoverTests.test_same_album_title_for_different_artists_and_missing_albums_stay_separate` | Gleicher Albumname bei A und B oder leerer Albumname | Dateien je Song | Nur erster Song erhält Bild |
| `test_artist_lines.ArtistBarsTests.test_artist_appears_on_first_wiedergabe` | A 2 min am 1., B 3 am 2. | Balken | Bei 0,5 s nur A 2, bei 1 s A 2 und B 3 |
| `test_artist_lines.ArtistLinesTests.test_leader_change` | A 2, B 1, am Folgetag B +19 min | Linien und Namen | A bleibt 2, B bei 0/0,5/1 s auf 1/10,5/20, y zwischen 288 und 960 |
| `test_artist_lines.ArtistLinesTests.test_selected_artist_before_first_wiedergabe_outside_top_30_and_back` | Tag 1 A 2 min, Tag 2 C 1 min, Tag 3 weitere 30 Artists je 3 min, Tag 4 C +19 min | Fokus und Linie | Tag 1/3/4 zeigt 0/1/20 min, bei 2,5 s zusätzlich 10,5, nach Löschen bleibt C in Top 30 |
| `test_artist_standings.ArtistCsvTests.test_only_overall_retains_the_leader_before_the_pause` | Early 7+7+6 min auf zwei Songs, 32 Tage später Late 5 | CSV | Fenster nur Late 5,00, gesamt davor Early 20,00 mit 3 Wiedergaben und 2 Songs |
| `test_artist_standings.ArtistCsvTests.test_exact_duration_then_playback_count_then_case_insensitive_name_then_spelling` | Zulu 2,25 min, Delta zweimal 1, Beta, alpha und Alpha je 2 | Beide CSV | Zulu, Delta, Alpha, alpha, Beta mit 2,25 bzw. 2,00 |
| `test_artist_standings.ArtistBrowserTests.test_only_overall_retains_the_leader_before_the_pause` | Early 7+7+6 min auf zwei Songs, 32 Tage später Late 5 | Browser-Endstand | Top 10 nur Late 5, Balken und Linien gesamt Early 20 vor Late 5 |
| `test_artist_standings.ArtistBrowserTests.test_longer_duration_leads_even_when_all_display_two_minutes` | Zulu 2,25 min, Delta zweimal 1, Beta, alpha und Alpha je 2 | Alle drei Browseransichten | Alle zeigen 2 min in Folge Zulu, Delta, Alpha, alpha, Beta |
| `test_calendar.CalendarTests.test_new_artists_enter_top_ten_on_first_listening_day` | Alpha 20 min Tag 1, Bravo 10 und Charlie 30 min Tag 2, 1 s/Tag | Top-10-Beschriftung in Ansicht und Film bei 1,5 und 0,9 s | Alpha durchgehend, Bravo und Charlie erst ab 1 s |
| `test_calendar.CalendarTests.test_leader_changes_on_exact_day_boundary` | A 2 min am 1.1., B 3 am 4.1., 0,1 s/Tag | Datum und Führung in beiden Gesamtansichten | 0,299 s zeigt 3.1. A, 0,3 s zeigt 4.1. B |
| `test_calendar.CalendarTests.test_calendar_and_table_after_listening_gap` | A 2 min am 29.11., B 3 und A 1 am 31.12., 0,1 s/Tag, Fenster 30 Tage | Kalender, Bereich und Tabelle | Start A, 1.–30.12. leer, 2.–31.12. B vor A auch nach Abspielen und Springen |
| `test_calendar.CalendarTests.test_january_project_starts_on_new_years_day` | A 2 min am 27.12.2023 und 1 min am 5.1.2024, jeweils ID a, WAV 4 s, Fenster 30 Tage, 0,1 s/Tag | Januarprojekt | Erster Kalendertag 01 |
| `test_export.AnnualExport.test_jahreswechsel_am_ersten_frame_im_januar` | 28.12. bis 4.1., täglich derselbe Spitzenreiter mit 120000 ms, Fenster 7 Tage, 3/7 s je Tag | Januarprojekt | Start bei Bild 52, Offset 52/30 s |
| `test_export.AnnualExport.test_kurzer_januar_hat_ein_bild_und_ton` | A 120000 ms am 31.12., keine weitere Wiedergabe am 1.1., 0,04 s je Tag | Januarfilm | Genau ein Bild und hörbare Samples |
| `test_export.AnnualExport.test_artist_modus_bleibt_im_leeren_jahresprojekt_erhalten` | Artist A 120000 ms am 28.11., danach leer bis 1.2., 1/30 s je Tag | Januarprojekt | tracks leer und artist_mode wahr |
| `test_export.AnnualExport.test_artist_jahresfilm_mit_und_ohne_modusangabe` | Artist A 120000 ms, PNG und Ton, mit und ohne Modus und Wertung | Jahresprojekt und AAC | Artist-Zeitwertung, Schritt 1, 120000 ms, identisches PNG und identischer nichtleerer Audiostream |
| `test_export.AnnualExport.test_alte_songdaten_anzahlwertung_stummes_projekt_kein_mp4` | 1.1.2024 Song von A mit 120000 ms, Fenster 7 Tage, ohne Wertung oder Aufnahme | Master und Fehlerstatus | plays, kein Audioelement, Mix oder MP4, Meldung „Tonspur fehlt“ |
| `test_export_missing.ExportWithGaps.test_missing_recording` | First 3 s, Second fehlt, Schritt 14 | CSV und Mix | ready 0–2, missing 2–4, Abbruch vor Rendern, mit Freigabe ab 2 s Stille |
| `test_export_missing.ExportWithGaps.test_short_recording` | First 3 s, Second 0,5 s, Schritt 14 | CSV und Mix | ready 0–2, short 2–4, Abbruch vor Rendern, mit Freigabe ab 2,5 s Stille |
| `test_export_missing.ExportWithGaps.test_allow_missing_still_requires_audio` | Beide fehlen mit --allow-missing | CSV und Fehlerstatus | Zweimal missing, „Tonspur fehlt“, kein Rendern |
| `test_history.HistoryTests.test_offline_time_counts_up_to_exactly_thirty_days_before_sync` | Synchronisation 31.1. mittags UTC, offline 30 Tage oder 1 s mehr zurück in s und ms | 30-Tage-Stände | Grenzfälle am 1.–30.1., ältere nur am 31.1. |
| `test_history.HistoryTests.test_identical_entries_both_count_towards_listening_time` | Echo zweimal identisch 2 min | Tagesstand | n=2, ms=240000 |
| `test_history.HistoryTests.test_entries_without_title_or_artist_are_excluded` | Fehlender Titel, fehlender Artist und Echo 1 min | Tagesstand | Nur Echo mit 60000 ms |
| `test_history.HistoryTests.test_no_qualifying_entries_explains_why_the_command_failed` | Leerer Titel oder Artist | Status und stderr | Fehler mit „No qualifying tracks“ |
| `test_import_stop.ImportTests.test_individual_photo_calls_without_batch` | Einzelner Artist mit gültiger lokaler Embed-Antwort | Porträt | JPG entspricht gelieferten Bytes |
| `test_import_stop.ImportTests.test_artist_block_stops_waiting_jobs_and_delayed_image` | Zehn Artists, verzögerte Song- oder Artist-Antwort, parallel HTTP 403 oder 429 | Fehler und Serverprotokoll | HTTP-Status in Diagnose, nach Sperre keine weiteren Anfragen |
| `test_import_stop.ImportTests.test_song_import_stops_at_first_block` | Zwei Songs, erste Antwort HTTP 403 oder 429 | Fehler und Serverprotokoll | Status in Diagnose, nur erster Embed-Abruf |
| `test_import_stop.ImportTests.test_both_imports_finish_all_downloads_without_block` | Zwei Songs und elf Artists mit lokalen Erfolgsantworten | Dateien | Zwei Cover, zwei MP3 und elf Porträts |
| `test_media.MediaSelection.test_startpunkt_und_tonspur_nutzen_dieselbe_m4a` | Gleicher Schlüssel, WAV 880 Hz ab 0 s, M4A 440 Hz ab 2 s, je 1 s Ton in 4 s Datei, Schritt 1 | Startposition und Mix | 2 s, 220 ±2 positive Nulldurchgänge von 0,25–0,75 s, manuelle 1,75 s bleiben |
| `test_media.MediaSelection.test_png_in_ansicht_film_und_jahresprojekt` | PNG und WebP, alte JPG entfernt | Ansicht, Film und Jahresprojekt | PNG bytegleich auch eingebettet, entferntes JPG fehlt im Jahresprojekt und bleibt im alten Film |
| `test_media.MediaSelection.test_jpeg_verhindert_fotoabruf` | Lokale Dateien .jpg und .jpeg unter zwei Profilschlüsseln mit ID A | Porträtimport | Keine Anfrage |
| `test_media.MediaSelection.test_portraet_unter_spaeterer_track_id_verhindert_fotoabruf` | IDs invalid, A, B, C und X. invalid.jpg und PNG unter X vorhanden | Porträtimport und Film | Kein Abruf, PNG bytegleich unter Artist-Schlüssel |
| `test_music.MusicCueTests.test_artist_top_10_repeats_song` | Artist, Fenster 30 Tage, 1 s/Tag, WAV 14 s mit und ohne gültige ID | Musikeinsätze | 0–10 und 10–12 s jeweils ab 1,25 s |
| `test_music.MusicCueTests.test_all_time_artists_repeat_short_recording_through_final_hold` | Gesamtwertung, 1 s/Tag, WAV 8 s mit und ohne gültige ID | Musikeinsätze | 0–6 ab 1, 6–11 und 11–16 ab 1,5 s |
| `test_music.MusicCueTests.test_song_top_10_keeps_one_cue_for_uninterrupted_lead` | Song ohne gültige ID, `--mode full --step 7`, WAV 14 s | Musikeinsätze | Einmal 0–12 ab 0 s |
| `test_music_selection.MusicSelectionTests.test_artist_top_10_selects_again_at_next_cue` | 1.1. First 3 min und Second 1 min, 6.1. Second +4 min, 12.1. First +1 min. Fenster 30 Tage, 1 s/Tag. Testtöne je 20 s ab 220 Hz (First) und 660 Hz (Second) | Mix und CSV | First 0–10, Second 10–12 jeweils ready ab 1,25 s, bei 9/11 s 630/750 Hz |
| `test_music_selection.MusicSelectionTests.test_artist_top_10_uses_next_longest_available_song_by_same_artist` | 1.1. Missing 5 min ohne Aufnahme, Fallback 3 min, Shortest 1 min, anderer Artist mit Rival 4 min. 3.1. Missing +1 min. Fenster 30 Tage, 1 s/Tag. Testtöne je 20 s ab 440 Hz (Fallback), 660 Hz (Shortest) und 880 Hz (Rival) | Mix und CSV | Fallback 0–3 ready ab 1,25 s, bei 1 s 530 Hz |
| `test_music_selection.MusicSelectionTests.test_song_top_10_restarts_at_selected_offset_after_empty_window` | Artist / Song je 1 min am 1., 11. und 13. Januar 2024. `--mode full --window 7 --step 7`. Testton 20 s ab 220 Hz unter `1d3a891bbf5cf055.wav`, `offsets.json` enthält `{"1d3a891bbf5cf055":2}` | Tagesstände, Mix und CSV | Nur 8. bis 10. Januar 2024 leer. Song 0–7 und 10–13 s jeweils ready ab 2 s, 7–10 s silence mit leerem Titel ab 0 s. Bei 1 und 11 s je 340 Hz, 8–9 s eine volle Sekunde nur Nullwerte |
| `test_rankings.RankingTests.test_search_keeps_ranks_and_follows_only_the_rolling_window` | 30.11. Band Alt 1 min, 31.12. Solo 50 min und Band 01 bis 32 jeweils Song A für (33 minus Bandnummer) min plus 1 min und Song B für 1 min, Suche band bei 375 und 1280 px | Treffer und sichtbare Spalten | 32/33 Treffer, Ränge 2–11/31, je zwei Songs, am Anfang nur im Fenster Rang 1 allein |
| `test_song_links.SongDataTests.test_most_frequent_track_id_is_the_main_link` | Nord Wind dreimal je 1 min am selben Tag mit IDs A B B | CSV und Tagesstand | Eine Zeile, n=3, IDs B,A und Hauptlink B |
| `test_song_links.SongDataTests.test_album_uses_full_history_and_song_identity_is_exact` | Nord Wind je 4 min am 1.1. Single (A), 2./3.1. Studio (B), 10.1. Compilation (A) zweimal und Studio (B) einmal. Am 10.1. Süd Wind 2 min und Nord Wind Live 1 min | 7-Tage-Stand und CSV | Drei getrennte Songs mit n=3,1,1, Album Studio aus gesamtem Verlauf |
| `test_song_links.SongDataTests.test_returning_leader_appears_once_and_invalid_id_keeps_song_without_link` | 1.1. West Welle 1 min ohne gültige ID, 2.1. Ost Flut 2 min mit ID B, 3.1. West Welle 3 min ohne gültige ID | Tagesstände und CSV | Welle, Flut, Welle mit n=1,1,2. In CSV Welle einmal ohne URL vor Flut mit B |
| `test_song_links.SongLinksTests.test_most_frequent_track_id_is_the_main_link` | Nord Wind dreimal je 1 min am selben Tag mit IDs A B B | Browserlinks | Genau zwei Links, Spotify führt zu B und V2 zu A |
| `test_song_links.SongLinksTests.test_search_finds_returning_leader_without_link_and_other_leader` | 1.1. West Welle 1 min ohne gültige ID, 2.1. Ost Flut 2 min mit ID B, 3.1. West Welle 3 min ohne gültige ID | Suchergebnisse | Welle nur einmal ohne Link, Flut mit B, Suche nach West bzw. Flut isoliert jeweils einen Treffer |
| `test_song_rankings.SongRankingTests.test_leader_depends_on_ranking` | A zweimal 31 s, B 90 s | Platz eins | Anzahl A, Zeit B |
| `test_song_rankings.SongRankingTests.test_top_ten_in_order` | Elf Songs mit 1–11 min | Beide Wertungen | Genau 11 bis 2 absteigend |
| `test_song_rankings.SongRankingTests.test_higher_playback_count_breaks_listening_time_tie` | A 40+50 s, B 90 s | Zeitwertung | A vor B mit je 90000 ms |
| `test_song_rankings.SongRankingTests.test_smaller_song_key_breaks_full_tie_in_either_input_order` | Band A und B je 60 s in beiden Reihenfolgen | Beide Wertungen | B 42b5fa490b4e7e37 vor A c53b3492e0291ecd |
| `test_song_rankings.SongRankingTests.test_longer_listening_time_wins_when_both_display_as_one_minute` | B 60 s, A 61 s | Zeitwertung | A vor B trotz gleicher Minutenanzeige |
| `test_song_rankings.SongRankingTests.test_next_songs_move_up_when_leader_expires_during_break` | 1.1. A 11 min, 2.1. B bis K mit 10 bis 1 min, Pause, 1.2. Later 1 min | Beide Wertungen und Fenster | Tag 7 bzw. 30 A–J, Folgetag B–K |
| `test_artists.ArtistTests.test_line_retains_history_before_entry_and_across_gaps` | Ab 28.2.2020 A 40+80 s, Tag 2 B 31 s, Tag 4 A +90 s | Linien | B ab Index 1 mit 31000 ms, A bei 0/3 mit 120000/210000 ms |
| `test_artists.ArtistTests.test_artist_years_use_minutes_without_a_ranking_field` | Altdaten mit isArtist, leer mit artist_mode, leere Songdaten mit und ohne minutes | Exportwertung | Beide Artist-Fälle minutes, Songs explizit minutes sonst plays |
| `test_artists.ArtistTests.test_sums_all_songs_without_expiring_history` | 1.12. A 60 s B 110 s, 1.1. A anderer Song 60 s | Gesamtwertung | 32 Tage, vor Ende B vorn, dann A mit 120000 ms, zwei Songs und zwei Wiedergaben |
| `test_artists.ArtistTests.test_reentry_counts_prior_minutes_outside_top_30` | Artists 0 bis 30 mit 60000 bis 60030 ms, am Folgetag Artist 0 +32000 ms | Gesamtwertung und Linie | Artist 0 zuerst außerhalb Top 30, dann vorn mit 92000 ms, Linie ab 60000 |
| `test_artists.ArtistTests.test_ties_and_safe_embedding` | A 80 s, B zweimal 40 s, Name `</script>` als Text | Gesamtwertung und HTML | B vor A, kein literales kleiner-als-Zeichen im eingebetteten Namen |
| `test_artists.ArtistTests.test_expiry_and_gaps` | A Tag 1 zweimal zusammen 120 s, B Tag 30 65 s, A Tag 62 90 s | 30-Tage-Stände | Tag 30 A B, 31 nur B und A auf null, 60 leer, Endstand nur A 90000 ms, eine Wiedergabe und ein Song |
| `test_artists.ArtistTests.test_rolling_counts_every_track_and_promotes_lower_ranks` | 30 Artists je 200 s, weiterer ab Tag 2 mit 60+70 s und Tag 31 +40 s | Top 10 und Endstand | Tag 30 außerhalb, Tag 31 allein mit 170000 ms, drei Wiedergaben und zwei Songs, zuerst der Song mit 60000+40000 ms |
| `test_race.ChartTests.test_skip_flags_are_independent` | Je 31 s mit skipped=true und trackdone, fwdbtn mit skipped=false und ohne skipped, endplay, ohne Flag sowie 30 s ohne Flag | Anzahlwertung | Nur endplay und beide ohne Flag zählen |
| `test_race.ChartTests.test_minutes_include_skips_above_30_seconds` | A 30000 ms, B 30001 übersprungen plus 31000, C 90000 fwdbtn | Zeitwertung | Nur C 90000 vor B 61001 |
| `test_race.ChartTests.test_cap_applies_to_individual_plays_and_ties_use_count` | A 25 min, B zweimal 5 min | Zeitwertung | Ohne Grenze A vorn, mit 10 min B vor A bei je 600000 ms |
| `test_race.ChartTests.test_offline_seconds_and_milliseconds_use_local_day` | Offline 31.12. 23:45 UTC als s und ms plus 500 ms, UTC+1 | Lokales Datum | Nur 1.1. mit n=2 |
| `test_race.ChartTests.test_invalid_or_online_offline_time_falls_back_to_ts` | Offline null, 0, ungültig, Zukunft, zu alt und online mit Offline-Zeit | Tagesstand | Alle sechs am 3.1. laut ts |
| `test_race.ChartTests.test_exclude_platform_is_exact_and_optional` | phone, phone 2, desktop | Anzahl im Tagesstand | Ohne Filter drei, nach Ausschluss phone und desktop nur phone 2 |
| `test_race.ChartTests.test_calendar_boundary_and_tie` | 31.12. A 31 s, 1.1. B 35 s C 29999 ms | Zeitwertung | Nur B vor A am 1.1. |
| `test_race.ChartTests.test_gaps_and_window_edges` | A am 1.1. und B am 1.2. | Führungsphasen | A für 7 bzw. 30 Tage, leer bis einschließlich 31.1., dann B |
| `test_race.ChartTests.test_continuous_winner` | A am 28.2. und 1.3.2024 | Führungsphase | Durchgehend einschließlich Schalttag, am Ende n=2 |
