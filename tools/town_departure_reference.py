"""Small exhaustive oracle for #1676. Fixtures supply trip values, not game defaults."""

from dataclasses import dataclass
from itertools import product


@dataclass(frozen=True)
class Supply:
    """One interchangeable pack stack, with at most one shop offer."""

    carried: int
    offered: int
    price: int


@dataclass(frozen=True)
class Departure:
    counts: tuple[int, ...]
    remaining_gold: int
    # Signed pack changes, one quantity command per changed group.
    changes: tuple[int, ...]


def solve(supplies, *, slots, gold, slot_cost, gold_value, kit_value):
    """Enumerate small no-selling fixtures. kit_value evaluates all counts together.

    The caller groups stack-compatible copies and limits each group to one
    legal stack. Other occupied slots are excluded from the supplied capacity.
    Surplus can be discarded for free. Home and quiver need separate models.
    """
    best = None
    best_rank = None
    ranges = [range(s.carried + s.offered + 1) for s in supplies]
    for counts in product(*ranges):
        occupied = sum(n > 0 for n in counts)
        if occupied > slots:
            continue
        changes = tuple(n - s.carried for n, s in zip(counts, supplies))
        spent = sum(max(delta, 0) * s.price for delta, s in zip(changes, supplies))
        if spent > gold:
            continue
        remaining = gold - spent
        score = kit_value(counts) - occupied * slot_cost + remaining * gold_value
        commands = sum(delta != 0 for delta in changes)
        rank = (score, -commands)
        if best_rank is None or rank > best_rank:
            best = Departure(counts, remaining, changes)
            best_rank = rank
    return best
