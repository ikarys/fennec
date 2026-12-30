"""How tasks are shown."""


def line(task):
    """One task."""
    by = f" (by {task.by})" if task.by else ""
    return f"{task.number}. {task.text}{by}"
