"""Where the tasks are kept: a JSON list, the oldest first."""

import json
import os
from dataclasses import asdict, dataclass


@dataclass
class Task:
    """Something to do."""

    number: int
    text: str
    by: str | None = None


def path():
    """The file of the list."""
    return os.environ.get("TODO_FILE", "todo.json")


def load():
    """The tasks, none when nothing was saved yet."""
    if not os.path.exists(path()):
        return []
    with open(path(), encoding="utf-8") as file:
        return [Task(**kept) for kept in json.load(file)]


def save(tasks):
    """Keeps these tasks."""
    with open(path(), "w", encoding="utf-8") as file:
        json.dump([asdict(task) for task in tasks], file)
