# Reset breeder confirmation after a colony clears

Finding 3 of #1744 is tracked in #1814. With breeder rate leave enabled,
a think with no known breeders resets both the leave and flight
confirmation streaks. A later colony on the same level starts counting
from zero. The Borg still withdraws a breeder-initiated leave once the
colony clears. An unrelated leave, an active flight, and the lost-level
decision keep their existing behavior.

The regression covers a four-think streak with a known breeder, the
disabled rate-leave setting, and the colony clearing before either
action began. A second test covers which goals can be withdrawn.

The retreat and pursuit choices in findings 1 and 2 remain on #1744.
