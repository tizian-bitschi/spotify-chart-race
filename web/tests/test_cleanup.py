from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

# The image generates zones.txt during the Rust build.
with patch.object(Path, "read_text", return_value="UTC"):
    import jobs


class CleanupTest(unittest.TestCase):
    @patch("jobs.adopt_render_processes")
    @patch("jobs.Thread.start")
    def test_retry_after_io_error_and_restart(self, _start, _adopt):
        with TemporaryDirectory() as root, patch.object(jobs, "ROOT", Path(root)):
            queue = jobs.Jobs()
            upload = Path(root) / "upload-test"
            upload.mkdir()
            (upload / "private.zip").touch()
            key = queue.submit("anna", upload)["url"].split("/")[-1]
            folder = Path(root) / key
            work = folder / "work"
            private = work / "private.zip"
            output = folder / "Charts.zip"
            output.touch()
            with patch("jobs.rmtree", side_effect=PermissionError(str(private))), \
                    patch.object(Path, "unlink", side_effect=PermissionError(str(output))), \
                    patch("sys.stderr") as log:
                queue.cancel("anna", key)
                queue.expire()
                self.assertTrue(private.exists())
                self.assertTrue(output.exists())
                self.assertNotIn(str(folder), str(log.write.call_args_list))
            queue.expire()
            self.assertFalse(work.exists())
            self.assertFalse(output.exists())
            work.mkdir()
            private.touch()
            jobs.Jobs()
            self.assertFalse(work.exists())


if __name__ == "__main__":
    unittest.main()
