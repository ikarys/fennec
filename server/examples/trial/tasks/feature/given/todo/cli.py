"""The commands."""

import argparse

from todo import render, store


def parser():
    """What can be typed."""
    root = argparse.ArgumentParser(prog="todo")
    commands = root.add_subparsers(dest="command", required=True)
    add = commands.add_parser("add")
    add.add_argument("text")
    commands.add_parser("list")
    done = commands.add_parser("done")
    done.add_argument("number", type=int)
    return root


def main(args):
    """Runs a command and gives its exit code."""
    asked = parser().parse_args(args)
    tasks = store.load()
    if asked.command == "add":
        number = max((task.number for task in tasks), default=0) + 1
        store.save([*tasks, store.Task(number, asked.text)])
    elif asked.command == "done":
        store.save([task for task in tasks if task.number != asked.number])
    else:
        for task in tasks:
            print(render.line(task))
    return 0
