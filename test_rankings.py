"""Check the generated Artist rankings in local Chrome."""

from browser_fixture import BrowserTestCase, build_charts, wiedergabe


class RankingTests(BrowserTestCase):
    def setUp(self):
        super().setUp()
        records = [
            wiedergabe("2023-11-30", "Band Alt", 1, "Intro"),
            wiedergabe("2023-12-31", "Solo", 50, "Intro"),
        ]
        for i in range(1, 33):
            name = f"Band {i:02}"
            records.extend([
                wiedergabe("2023-12-31", name, 33 - i, "A"),
                wiedergabe("2023-12-31", name, 1, "A"),
                wiedergabe("2023-12-31", name, 1, "B"),
            ])
        for args in (["--window", "30"], [], ["--lines"]):
            build_charts(self.folder, records, *args)

    def test_search_keeps_ranks_and_follows_only_the_rolling_window(self):
        page = self.page
        for title, limit in [("30-Day-Artists", 10), ("All-Time-Artists", 30),
                             ("All-Time-Artists-Lines", 30)]:
            for width in (375, 1280):
                with self.subTest(title=title, width=width):
                    page.set_viewport_size(dict(width=width, height=800))
                    page.goto((self.folder / (title + ".html")).as_uri())
                    self.assertIn(f"Top {limit}", page.title())
                    self.assertIn(f"Top {limit}", page.inner_text("#summary + p"))
                    self.assertEqual(page.locator("#results tr").count(), limit)
                    page.fill("#query", "band")
                    ranks = page.locator("#results td:first-child")
                    expected = [str(n) for n in range(2, limit + 2)]
                    self.assertEqual(ranks.all_inner_texts(), expected)
                    hits = 32 if limit == 10 else 33
                    self.assertEqual(page.inner_text("#more"), f"{hits} Treffer · {limit} angezeigt")
                    songs = page.locator("#results td:last-child")
                    self.assertEqual(songs.all_inner_texts(), ["2"] * limit)
                    self.assertTrue(songs.evaluate_all("""cells => cells.every(cell => {
                        const rect = cell.getBoundingClientRect();
                        return rect.width > 0 && rect.right <= window.innerWidth;
                    })"""))
                    page.press("#seek", "Home")
                    self.assertEqual(ranks.all_inner_texts(), ["1"] if limit == 10 else expected)
                    page.press("#seek", "End")
                    self.assertEqual(ranks.all_inner_texts(), expected)
