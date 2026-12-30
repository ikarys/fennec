import contextlib
import io
import os
import tempfile
import unittest

from todo.cli import main


class Todo(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        os.environ["TODO_FILE"] = os.path.join(folder.name, "todo.json")

    def shown(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            main(["list"])
        return out.getvalue().splitlines()

    def test_tasks_are_added_and_done(self):
        main(["add", "bread"])
        main(["add", "milk"])
        main(["done", "1"])
        self.assertEqual(self.shown(), ["2. milk"])


if __name__ == "__main__":
    unittest.main()
