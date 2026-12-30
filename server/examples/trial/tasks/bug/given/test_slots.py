import unittest

from slots import free_slots


class FreeSlots(unittest.TestCase):
    def test_a_day_with_two_meetings(self):
        self.assertEqual(
            free_slots([(600, 660), (780, 840)], 540, 1080, 30),
            [(540, 600), (660, 780), (840, 1080)],
        )

    def test_a_short_meeting_inside_a_long_one(self):
        self.assertEqual(free_slots([(600, 900), (630, 660)], 600, 1080, 30), [(900, 1080)])


if __name__ == "__main__":
    unittest.main()
