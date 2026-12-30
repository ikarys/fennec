import unittest

from slots import free_slots


class Hidden(unittest.TestCase):
    def test_a_slot_of_exactly_the_length_counts(self):
        self.assertEqual(free_slots([(570, 1050)], 540, 1080, 30), [(540, 570), (1050, 1080)])

    def test_meetings_out_of_the_day(self):
        self.assertEqual(free_slots([(400, 560), (1000, 1200), (1300, 1400)], 540, 1080, 30), [(560, 1000)])
        self.assertEqual(free_slots([(1200, 1300)], 540, 1080, 30), [(540, 1080)])
        self.assertEqual(free_slots([(300, 400)], 540, 1080, 30), [(540, 1080)])

    def test_the_meetings_are_left_as_they_are(self):
        busy = [(780, 840), (600, 660)]
        free_slots(busy, 540, 1080, 30)
        self.assertEqual(busy, [(780, 840), (600, 660)])

    def test_nothing_planned_and_nothing_free(self):
        self.assertEqual(free_slots([], 540, 1080, 30), [(540, 1080)])
        self.assertEqual(free_slots([(500, 1100)], 540, 1080, 30), [])
