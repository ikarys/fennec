"""The commands."""

import argparse
from datetime import date

from todo import render, store


def day(text):
    """A date, written the one way it is kept."""
    return date.fromisoformat(text).isoformat()


def parser():
    """What can be typed."""
    root = argparse.ArgumentParser(prog="todo")
    commands = root.add_subparsers(dest="command", required=True)
    add = commands.add_parser("add")
    add.add_argument("text")
    add.add_argument("--by", type=day)
    shown = commands.add_parser("list")
    shown.add_argument("--late", action="store_true")
    done = commands.add_parser("done")
    done.add_argument("number", type=int)
    return root


def main(args):
    """Runs a command and gives its exit code."""
    asked = parser().parse_args(args)
    tasks = store.load()
    if asked.command == "add":
        number = max((task.number for task in tasks), default=0) + 1
        store.save([*tasks, store.Task(number, asked.text, asked.by)])
    elif asked.command == "done":
        store.save([task for task in tasks if task.number != asked.number])
    else:
        today = date.today().isoformat()
        for task in sorted(tasks, key=lambda task: task.by or "9999-99-99"):
            if asked.late and not (task.by and task.by < today):
                continue
            print(render.line(task))
    return 0
