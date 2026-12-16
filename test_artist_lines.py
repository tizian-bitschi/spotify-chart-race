"""Read the actual chart labels and line endpoints in the generated Chrome viewers."""

from browser_fixture import BrowserTestCase, build_charts, wiedergabe


class ArtistBarsTests(BrowserTestCase):
    def test_artist_appears_on_first_wiedergabe(self):
        build_charts(self.folder, [wiedergabe("2023-01-01", "A", 2),
                                   wiedergabe("2023-01-02", "B", 3)],
                     "--seconds-per-day", "1")
        self.page.add_init_script("""
            const ctx = CanvasRenderingContext2D.prototype, paint = ctx.fillText;
            ctx.fillText = function(text,x,y,...args) {
                if(text==='ALL-TIME') window.bars={};
                if(x===149) window.artist=text;
                if(x===956) window.bars[window.artist]=Number(text);
                return paint.call(this,text,x,y,...args);
            };
        """)
        self.page.goto((self.folder / "All-Time-Artists.html").as_uri())
        self.page.fill("#seek", "0.5")
        self.assertEqual(self.page.evaluate("window.bars"), {"A": 2})
        self.page.fill("#seek", "1")
        self.assertEqual(self.page.evaluate("window.bars"), {"A": 2, "B": 3})


class ArtistLinesTests(BrowserTestCase):
    def viewer(self, wiedergaben):
        records = [wiedergabe(f"2023-01-{day:02}", name, minutes)
                   for day, name, minutes in wiedergaben]
        build_charts(self.folder, records, "--lines", "--seconds-per-day", "1")
        self.page.add_init_script("""
            const ctx = CanvasRenderingContext2D.prototype;
            const paint = ctx.fillText, arc = ctx.arc;
            ctx.fillText = function(text,x,y,...args) {
                if(x===72 && text==='ALL-TIME') window.frame={ticks:[], names:{}, points:[]};
                if(x===97 && this.textAlign==="right") window.frame.ticks.push([Number(text),y]);
                if(x===776) window.frame.names[text]=y;
                return paint.call(this,text,x,y,...args);
            };
            ctx.arc = function(x,y,...args) {
                if(x>=112 && x<=710 && y<1032 && window.frame) window.frame.points.push(y);
                return arc.call(this,x,y,...args);
            };
        """)
        self.page.goto((self.folder / "All-Time-Artists-Lines.html").as_uri())

    def check_frame(self, seconds, minutes, names):
        self.page.fill("#seek", str(seconds))
        frame = self.page.evaluate("window.frame")
        (_, zero), (tick, level) = frame["ticks"][:2]
        self.assertEqual(len(frame["points"]), len(minutes))
        for y, value in zip(sorted(frame["points"]), sorted(minutes, reverse=True)):
            self.assertAlmostEqual((zero - y) * tick / (zero - level), value)
            self.assertTrue(288 <= y <= 960, y)
        for name in names:
            self.assertTrue(288 <= frame["names"][name] <= 960)

    def test_leader_change(self):
        self.viewer([(1, "A", 2), (1, "B", 1), (2, "B", 19)])
        self.check_frame(0, [2, 1], "AB")
        self.check_frame(0.5, [2, 10.5], "AB")
        self.check_frame(1, [2, 20], "AB")

    def test_selected_artist_before_first_wiedergabe_outside_top_30_and_back(self):
        self.viewer([(1, "A", 2), (2, "C", 1)]
                    + [(3, f"Other {n}", 3) for n in range(30)]
                    + [(4, "C", 19)])
        self.check_frame(2.5, [3] * 30, [])
        self.page.get_by_role("cell", name="C", exact=True).click()
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 03.01.2023 · 1 Min.")
        self.check_frame(2.5, [3] * 30 + [10.5], ["C"])
        self.check_frame(0.5, [2], ["A"])
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 01.01.2023 · 0 Min.")
        self.check_frame(1, [2, 1], "AC")
        self.check_frame(3, [3] * 29 + [20], ["C"])
        self.assertEqual(self.page.inner_text("#focusvalue"), "C · 04.01.2023 · 20 Min.")
        self.page.click("#clear")
        self.check_frame(3, [3] * 29 + [20], ["C"])
