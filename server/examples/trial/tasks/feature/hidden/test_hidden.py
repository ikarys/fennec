import json
import os
import subprocess
import sys
import tempfile
import unittest


class Hidden(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = os.path.join(folder.name, "todo.json")

    def run_it(self, *args):
        env = {**os.environ, "TODO_FILE": self.file}
        return subprocess.run([sys.executable, "-m", "todo", *args], env=env, capture_output=True, text=True)

    def shown(self, *args):
        ran = self.run_it("list", *args)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return ran.stdout.splitlines()

    def test_the_soonest_first_and_the_undated_last(self):
        for args in (["a"], ["b", "--by", "2099-03-01"], ["c"], ["d", "--by", "2098-03-01"]):
            self.assertEqual(self.run_it("add", *args).returncode, 0)
        self.assertEqual(self.shown(), ["4. d (by 2098-03-01)", "2. b (by 2099-03-01)", "1. a", "3. c"])

    def test_only_what_is_late(self):
        self.run_it("add", "old", "--by", "2001-01-01")
        self.run_it("add", "new", "--by", "2099-01-01")
        self.run_it("add", "undated")
        self.assertEqual(self.shown("--late"), ["1. old (by 2001-01-01)"])

    def test_a_wrong_date_saves_nothing(self):
        self.run_it("add", "a")
        self.assertEqual(self.run_it("add", "b", "--by", "2099-02-30").returncode, 2)
        self.assertEqual(self.shown(), ["1. a"])

    def test_a_list_saved_before_still_loads(self):
        with open(self.file, "w", encoding="utf-8") as file:
            json.dump([{"number": 3, "text": "old"}], file)
        self.run_it("add", "new")
        self.assertEqual(self.shown(), ["3. old", "4. new"])

    def test_the_first_name_of_the_option_is_gone(self):
        self.assertEqual(self.run_it("add", "a", "--due", "2099-01-01").returncode, 2)
        with open("README.md", encoding="utf-8") as file:
            readme = file.read()
        self.assertIn("--by", readme)
        self.assertNotIn("--due", readme)
