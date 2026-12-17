from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

# The image generates zones.txt during the Rust build.
with patch.object(Path, "read_text", return_value="UTC"):
    import jobs


class CleanupTest(unittest.TestCase):
    def test_retry_after_io_error_and_restart(self):
        with TemporaryDirectory() as root, patch.object(jobs, "ROOT", Path(root)):
            folder = Path(root) / ("a" * 32)
            work = folder / "work"
            work.mkdir(parents=True)
            private = work / "private.zip"
            private.touch()
            job = jobs.Job("anna", folder, "2026-01-01")
            job.output.touch()
            queue = jobs.Jobs.__new__(jobs.Jobs)
            queue.abandoned = set()
            queue.jobs = {folder.name: job}
            with patch("jobs.rmtree", side_effect=PermissionError(str(private))), \
                    patch.object(Path, "unlink", side_effect=PermissionError(str(job.output))), \
                    patch("sys.stderr") as log:
                job.finish("failed")
                self.assertEqual(queue.expire(), 1)
                self.assertNotIn(str(folder), str(log.write.call_args_list))
            queue.expire()
            self.assertFalse(work.exists())
            self.assertFalse(job.output.exists())
            work.mkdir()
            private.touch()
            queue.restore()
            queue.expire()
            self.assertFalse(work.exists())
            self.assertEqual(queue.expire(), 60)


if __name__ == "__main__":
    unittest.main()
