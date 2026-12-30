"""Free slots of a day, for the agenda. Times are minutes since midnight."""


def free_slots(busy, start, end, length):
    """Gives the free slots between `start` and `end` as `(from, to)`, in order.

    `busy` holds the meetings as `(from, to)`, in any order; they may overlap, or begin before `start` or end after
    `end`. Only slots of at least `length` minutes are given: one of exactly `length` counts. `busy` is left as it is.
    """
    slots = []
    cursor = start
    for begin, finish in sorted(busy):
        if min(begin, end) - cursor >= length:
            slots.append((cursor, min(begin, end)))
        cursor = max(cursor, finish)
    if end - cursor >= length:
        slots.append((cursor, end))
    return slots
