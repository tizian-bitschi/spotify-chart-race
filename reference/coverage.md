# Abnahmematrix

Die [Referenz](cases.md) enthält Eingaben und Sollwerte aus dem Stand `8b6cee3`.
Die Tabelle ordnet den 69 bisherigen Tests und dem separaten Filmtest je einen
oder mehrere Nachweise zu. Bei parametrisierten Playwright-Tests steht der
gleichbleibende Teil des Testnamens in der Tabelle.

- `cargo test --locked` prüft die CLI mit künstlichen ZIPs, lokalen Diensten
  und Testmedien. Die Exporttests verwenden eine einfarbige Ersatzszene.
- [Browserabnahme](../docs/songs.md#browserabnahme) führt die Tests in Chrome
  oder Edge aus. Für den Artist-Export erzeugt FFmpeg ein Testvideo. Der Browser
  öffnet das erzeugte Jahresprojekt und prüft die Szene.
- Fall 1 benötigt den [echten Filmtest](../docs/export.md#abnahme). Starte
  `cargo test --locked --test film -- --ignored --nocapture` zusätzlich.
  Dieser Test vergleicht Bild und Ton aller drei MP4-Dateien.

| Nr. | Referenzfall | Testdatei und Testname |
| --- | --- | --- |
| 1 | `mp4_check.YearBoundary.test_jahreswechsel` | [film.rs](../tests/film.rs) `jahreswechsel` |
| 2 | `test_album_covers.AlbumCoverTests.test_song_without_track_id_shares_album_cover_in_either_order` | [spotify.rs](../tests/spotify.rs) `cover_shared_in_both_orders_without_id` |
| 3 | `test_album_covers.AlbumCoverTests.test_existing_album_cover_avoids_download_and_preserves_other_formats` | [spotify.rs](../tests/spotify.rs) `local_formats_and_alternate_ids_survive` |
| 4 | `test_album_covers.AlbumCoverTests.test_next_song_supplies_cover_and_repeat_import_fills_missing_picture` | [spotify.rs](../tests/spotify.rs) `import_uses_later_song_and_fills_gaps_on_repeat` |
| 5 | `test_album_covers.AlbumCoverTests.test_same_album_title_for_different_artists_and_missing_albums_stay_separate` | [spotify.rs](../tests/spotify.rs) `no_cover_shared_across_artists_or_empty_albums` |
| 6 | `test_artist_lines.ArtistBarsTests.test_artist_appears_on_first_wiedergabe` | [overall.spec.ts](../browser/overall.spec.ts) `Balken erscheinen ab der ersten Wiedergabe` |
| 7 | `test_artist_lines.ArtistLinesTests.test_leader_change` | [overall.spec.ts](../browser/overall.spec.ts) `Linien zeigen den Rangwechsel auch zwischen zwei Tagen` |
| 8 | `test_artist_lines.ArtistLinesTests.test_selected_artist_before_first_wiedergabe_outside_top_30_and_back` | [overall.spec.ts](../browser/overall.spec.ts) `Die ausgewählte Linie bleibt außerhalb der Top 30 sichtbar`<br>[overall.spec.ts](../browser/overall.spec.ts) `Die Linie beginnt vor dem ersten Eintritt in die Top 30` |
| 9 | `test_artist_standings.ArtistCsvTests.test_only_overall_retains_the_leader_before_the_pause` | [artists.rs](../tests/artists.rs) `only_overall_csv_keeps_the_leader_before_a_pause` |
| 10 | `test_artist_standings.ArtistCsvTests.test_exact_duration_then_playback_count_then_case_insensitive_name_then_spelling` | [artists.rs](../tests/artists.rs) `milliseconds_before_wiedergaben_then_unicode_casefold_then_spelling`<br>[artists.rs](../tests/artists.rs) `full_window_standings_follow_duration_count_casefold_and_spelling` |
| 11 | `test_artist_standings.ArtistBrowserTests.test_only_overall_retains_the_leader_before_the_pause` | [overall.spec.ts](../browser/overall.spec.ts) `behält die Führung vor einer Hörpause im Endstand`<br>[artist-window.spec.ts](../browser/artist-window.spec.ts) `Die Suche findet auch Platz 11 und folgt dem Wertungsfenster` |
| 12 | `test_artist_standings.ArtistBrowserTests.test_longer_duration_leads_even_when_all_display_two_minutes` | [overall.spec.ts](../browser/overall.spec.ts) `sortiert vor dem Runden`<br>[artist-window.spec.ts](../browser/artist-window.spec.ts) `Exakte Hördauer und Gleichstand bestimmen den Endstand` |
| 13 | `test_calendar.CalendarTests.test_new_artists_enter_top_ten_on_first_listening_day` | [artist-window.spec.ts](../browser/artist-window.spec.ts) `Neue Artists erscheinen ab ihrem ersten Hörtag`<br>[projects.spec.ts](../browser/projects.spec.ts) `Neue Artists erscheinen ab ihrem ersten Hörtag im Film` |
| 14 | `test_calendar.CalendarTests.test_leader_changes_on_exact_day_boundary` | [overall.spec.ts](../browser/overall.spec.ts) `wechselt Datum und Führung nach genau drei Tagen`<br>[projects.spec.ts](../browser/projects.spec.ts) `Gesamtwertung wechselt bei 0,3 s die Führung` |
| 15 | `test_calendar.CalendarTests.test_calendar_and_table_after_listening_gap` | [artist-window.spec.ts](../browser/artist-window.spec.ts) `Kalender, Wertungsfenster und Tabelle folgen dem gewählten Tag` |
| 16 | `test_calendar.CalendarTests.test_january_project_starts_on_new_years_day` | [projects.spec.ts](../browser/projects.spec.ts) `Der Artist-Export beginnt im Januar am ersten Tag` |
| 17 | `test_export.AnnualExport.test_jahreswechsel_am_ersten_frame_im_januar` | [export.rs](../tests/export.rs) `january_starts_on_frame_52` |
| 18 | `test_export.AnnualExport.test_kurzer_januar_hat_ein_bild_und_ton` | [export.rs](../tests/export.rs) `short_january_has_one_frame_and_sound` |
| 19 | `test_export.AnnualExport.test_artist_modus_bleibt_im_leeren_jahresprojekt_erhalten` | [export.rs](../tests/export.rs) `empty_january_preserves_artist_mode` |
| 20 | `test_export.AnnualExport.test_artist_jahresfilm_mit_und_ohne_modusangabe` | [export.rs](../tests/export.rs) `artist_legacy_preserves_audio_and_portrait` |
| 21 | `test_export.AnnualExport.test_alte_songdaten_anzahlwertung_stummes_projekt_kein_mp4` | [export.rs](../tests/export.rs) `silent_legacy_song` |
| 22 | `test_export_missing.ExportWithGaps.test_missing_recording` | [export.rs](../tests/export.rs) `missing_and_short_recordings_require_permission` |
| 23 | `test_export_missing.ExportWithGaps.test_short_recording` | [export.rs](../tests/export.rs) `missing_and_short_recordings_require_permission` |
| 24 | `test_export_missing.ExportWithGaps.test_allow_missing_still_requires_audio` | [export.rs](../tests/export.rs) `missing_and_short_recordings_require_permission` |
| 25 | `test_history.HistoryTests.test_offline_time_counts_up_to_exactly_thirty_days_before_sync` | [history.rs](../tests/history.rs) `offline_time_applies_only_within_thirty_days_before_sync`<br>[songs.rs](../tests/songs.rs) `eleventh_song_moves_up_during_break_after_leader_expires` |
| 26 | `test_history.HistoryTests.test_identical_entries_both_count_towards_listening_time` | [history.rs](../tests/history.rs) `summary_counts_duplicates_across_files_in_local_time`<br>[history.rs](../tests/history.rs) `same_song_keeps_one_key_and_all_valid_ids_in_frequency_order` |
| 27 | `test_history.HistoryTests.test_entries_without_title_or_artist_are_excluded` | [history.rs](../tests/history.rs) `rankings_apply_different_skip_and_duration_rules_before_capping` |
| 28 | `test_history.HistoryTests.test_no_qualifying_entries_explains_why_the_command_failed` | [songs.rs](../tests/songs.rs) `invalid_options_and_empty_history_fail_without_output` |
| 29 | `test_import_stop.ImportTests.test_individual_photo_calls_without_batch` | [spotify.rs](../tests/spotify.rs) `portrait_matches_artist_by_name_after_missing_song` |
| 30 | `test_import_stop.ImportTests.test_artist_block_stops_waiting_jobs_and_delayed_image` | [spotify.rs](../tests/spotify.rs) `portrait_block_stops_queued_jobs_and_delayed_responses` |
| 31 | `test_import_stop.ImportTests.test_song_import_stops_at_first_block` | [spotify.rs](../tests/spotify.rs) `block_stops_every_following_request` |
| 32 | `test_import_stop.ImportTests.test_both_imports_finish_all_downloads_without_block` | [spotify.rs](../tests/spotify.rs) `separate_albums_and_daily_window`<br>[spotify.rs](../tests/spotify.rs) `portraits_complete_eleven_downloads` |
| 33 | `test_media.MediaSelection.test_startpunkt_und_tonspur_nutzen_dieselbe_m4a` | [music.rs](../tests/music.rs) `automatic_offset_and_mix_use_the_same_m4a_before_wav` |
| 34 | `test_media.MediaSelection.test_png_in_ansicht_film_und_jahresprojekt` | [projects.spec.ts](../browser/projects.spec.ts) `Nur das aktuelle Porträt gelangt ins Jahresprojekt`<br>[artist-window.spec.ts](../browser/artist-window.spec.ts) `Ein später ergänztes Porträt bleibt ohne Bilddatei sichtbar` |
| 35 | `test_media.MediaSelection.test_jpeg_verhindert_fotoabruf` | [spotify.rs](../tests/spotify.rs) `existing_portraits_avoid_all_requests` |
| 36 | `test_media.MediaSelection.test_portraet_unter_spaeterer_track_id_verhindert_fotoabruf` | [spotify.rs](../tests/spotify.rs) `existing_portraits_avoid_all_requests`<br>[projects.spec.ts](../browser/projects.spec.ts) `Nur das aktuelle Porträt gelangt ins Jahresprojekt` |
| 37 | `test_music.MusicCueTests.test_artist_top_10_repeats_song` | [music.rs](../tests/music.rs) `same_song_restarts_through_final_hold` |
| 38 | `test_music.MusicCueTests.test_all_time_artists_repeat_short_recording_through_final_hold` | [music.rs](../tests/music.rs) `same_song_restarts_through_final_hold` |
| 39 | `test_music.MusicCueTests.test_song_top_10_keeps_one_cue_for_uninterrupted_lead` | [music.rs](../tests/music.rs) `uninterrupted_lead_uses_one_cue` |
| 40 | `test_music_selection.MusicSelectionTests.test_artist_top_10_selects_again_at_next_cue` | [music.rs](../tests/music.rs) `window_reselects_by_listening_time_at_cue_start` |
| 41 | `test_music_selection.MusicSelectionTests.test_artist_top_10_uses_next_longest_available_song_by_same_artist` | [music.rs](../tests/music.rs) `window_skips_missing_recordings_of_the_leader` |
| 42 | `test_music_selection.MusicSelectionTests.test_song_top_10_restarts_at_selected_offset_after_empty_window` | [music.rs](../tests/music.rs) `pause_restarts_at_selected_offset` |
| 43 | `test_rankings.RankingTests.test_search_keeps_ranks_and_follows_only_the_rolling_window` | [rankings.spec.ts](../browser/rankings.spec.ts) `behält die Ränge bei der Suche mit` |
| 44 | `test_song_links.SongDataTests.test_most_frequent_track_id_is_the_main_link` | [history.rs](../tests/history.rs) `same_song_keeps_one_key_and_all_valid_ids_in_frequency_order`<br>[songs.rs](../tests/songs.rs) `matches_reference_files` |
| 45 | `test_song_links.SongDataTests.test_album_uses_full_history_and_song_identity_is_exact` | [songs.rs](../tests/songs.rs) `song_identity_uses_artist_and_title_and_album_uses_full_history` |
| 46 | `test_song_links.SongDataTests.test_returning_leader_appears_once_and_invalid_id_keeps_song_without_link` | [songs.rs](../tests/songs.rs) `returning_leader_with_invalid_id_appears_once_without_url` |
| 47 | `test_song_links.SongLinksTests.test_most_frequent_track_id_is_the_main_link` | [songs.spec.ts](../browser/songs.spec.ts) `Die häufigste Spotify-ID steht vor V2` |
| 48 | `test_song_links.SongLinksTests.test_search_finds_returning_leader_without_link_and_other_leader` | [songs.spec.ts](../browser/songs.spec.ts) `Die Suche findet jeden Spitzenreiter einmal in Reihenfolge der ersten Führung` |
| 49 | `test_song_rankings.SongRankingTests.test_leader_depends_on_ranking` | [songs.rs](../tests/songs.rs) `matches_reference_files` |
| 50 | `test_song_rankings.SongRankingTests.test_top_ten_in_order` | [songs.rs](../tests/songs.rs) `eleventh_song_moves_up_during_break_after_leader_expires` |
| 51 | `test_song_rankings.SongRankingTests.test_higher_playback_count_breaks_listening_time_tie` | [songs.rs](../tests/songs.rs) `grenze_pro_wiedergabe_aendert_spitzenreiter_bei_gleicher_hoerdauer` |
| 52 | `test_song_rankings.SongRankingTests.test_smaller_song_key_breaks_full_tie_in_either_input_order` | [songs.rs](../tests/songs.rs) `compare_ms_before_rounding_then_key_regardless_of_input_order` |
| 53 | `test_song_rankings.SongRankingTests.test_longer_listening_time_wins_when_both_display_as_one_minute` | [songs.rs](../tests/songs.rs) `compare_ms_before_rounding_then_key_regardless_of_input_order` |
| 54 | `test_song_rankings.SongRankingTests.test_next_songs_move_up_when_leader_expires_during_break` | [songs.rs](../tests/songs.rs) `eleventh_song_moves_up_during_break_after_leader_expires` |
| 55 | `test_artists.ArtistTests.test_line_retains_history_before_entry_and_across_gaps` | [artists.rs](../tests/artists.rs) `lines_keep_every_artist_before_entry_and_through_reentry`<br>[overall.spec.ts](../browser/overall.spec.ts) `Die ausgewählte Linie bleibt außerhalb der Top 30 sichtbar` |
| 56 | `test_artists.ArtistTests.test_artist_years_use_minutes_without_a_ranking_field` | [export.rs](../tests/export.rs) `artist_legacy_preserves_audio_and_portrait`<br>[export.rs](../tests/export.rs) `empty_chart_ranking` |
| 57 | `test_artists.ArtistTests.test_sums_all_songs_without_expiring_history` | [artists.rs](../tests/artists.rs) `second_song_takes_overall_lead_after_a_month` |
| 58 | `test_artists.ArtistTests.test_reentry_counts_prior_minutes_outside_top_30` | [artists.rs](../tests/artists.rs) `lines_keep_every_artist_before_entry_and_through_reentry`<br>[overall.spec.ts](../browser/overall.spec.ts) `Die Linie beginnt vor dem ersten Eintritt in die Top 30` |
| 59 | `test_artists.ArtistTests.test_ties_and_safe_embedding` | [artists.rs](../tests/artists.rs) `milliseconds_before_wiedergaben_then_unicode_casefold_then_spelling`<br>[artists.rs](../tests/artists.rs) `json_escapes_script_tags_and_preserves_artist_names`<br>[overall.spec.ts](../browser/overall.spec.ts) `findet auch Platz 31 und behandelt Namen als Text` |
| 60 | `test_artists.ArtistTests.test_expiry_and_gaps` | [artists.rs](../tests/artists.rs) `expiry_resets_changes_and_leaves_empty_days` |
| 61 | `test_artists.ArtistTests.test_rolling_counts_every_track_and_promotes_lower_ranks` | [artists.rs](../tests/artists.rs) `promotes_lower_ranks_with_all_songs_intact` |
| 62 | `test_race.ChartTests.test_skip_flags_are_independent` | [songs.rs](../tests/songs.rs) `jedes_sprungmerkmal_schliesst_die_wiedergabe_einzeln_aus` |
| 63 | `test_race.ChartTests.test_minutes_include_skips_above_30_seconds` | [songs.rs](../tests/songs.rs) `minutes_count_skips_above_thirty_seconds_in_full` |
| 64 | `test_race.ChartTests.test_cap_applies_to_individual_plays_and_ties_use_count` | [songs.rs](../tests/songs.rs) `grenze_pro_wiedergabe_aendert_spitzenreiter_bei_gleicher_hoerdauer` |
| 65 | `test_race.ChartTests.test_offline_seconds_and_milliseconds_use_local_day` | [history.rs](../tests/history.rs) `offline_seconds_and_milliseconds_use_local_new_year` |
| 66 | `test_race.ChartTests.test_invalid_or_online_offline_time_falls_back_to_ts` | [history.rs](../tests/history.rs) `invalid_or_online_offline_timestamp_uses_sync_day` |
| 67 | `test_race.ChartTests.test_exclude_platform_is_exact_and_optional` | [history.rs](../tests/history.rs) `exact_platform_filter_is_optional` |
| 68 | `test_race.ChartTests.test_calendar_boundary_and_tie` | [songs.rs](../tests/songs.rs) `january_includes_december_and_excludes_short_songs` |
| 69 | `test_race.ChartTests.test_gaps_and_window_edges` | [songs.rs](../tests/songs.rs) `matches_reference_files` |
| 70 | `test_race.ChartTests.test_continuous_winner` | [songs.rs](../tests/songs.rs) `continuous_leader_over_leap_day` |
