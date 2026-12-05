import argparse
import datetime
import importlib.util
import re
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location('ci_contention', Path(__file__).resolve().parents[1] / 'ci-contention.py')
cc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cc)

T0 = datetime.datetime(2026, 11, 28, 12, 0, tzinfo=datetime.timezone.utc)


def at(seconds):
    return T0 + datetime.timedelta(seconds=seconds)


def job(created, waited, ran):
    c = at(created)
    s = c + datetime.timedelta(seconds=waited)
    return {'created': c, 'started': s, 'completed': s + datetime.timedelta(seconds=ran), 'name': 'j', 'run': 1, 'branch': 'x'}


class FakeApi:
    """The runs listing as GitHub serves it: total_count is true, but at most `hard_cap` rows can be
    paged through and the rest come back as empty pages with HTTP 200."""

    def __init__(self, created_seconds, hard_cap=1000, lie_about_total=0):
        self.runs = [{'id': i + 1, 'created_at': cc.stamp(at(s)), 'head_branch': 'b'} for i, s in enumerate(created_seconds)]
        self.hard_cap, self.lie = hard_cap, lie_about_total
        self.queries = 0

    def __call__(self, path):
        self.queries += 1
        m = re.search(r'per_page=(\d+)&page=(\d+)&created=(.+)$', path)
        per_page, page, window = int(m.group(1)), int(m.group(2)), m.group(3).replace('%3A', ':')
        lo, hi = (cc.parse_time(x) for x in window.split('..'))
        inside = [r for r in self.runs if lo <= cc.parse_time(r['created_at']) <= hi]
        rows = inside[:self.hard_cap][(page - 1) * per_page: page * per_page]
        return {'total_count': len(inside) - self.lie, 'workflow_runs': rows}


class CollectionTest(unittest.TestCase):
    def test_a_range_over_the_api_cap_is_split_and_every_run_collected(self):
        api = FakeApi(range(0, 5000, 10), hard_cap=60)           # 500 runs, only 60 retrievable per query
        runs = cc.list_runs('o/r', 'w.yml', at(0), at(5000), api, cap=50)
        self.assertEqual(len(runs), 500)
        self.assertGreater(api.queries, 10)

    def test_a_query_that_would_lose_runs_stops_instead_of_reporting(self):
        api = FakeApi(range(0, 500, 5), hard_cap=60)             # 100 runs, 60 retrievable, no splitting asked
        with self.assertRaises(SystemExit) as got:
            cc.list_runs('o/r', 'w.yml', at(0), at(500), api, cap=1000)
        self.assertIn('GitHub reports 100 runs, 60 collected', str(got.exception))

    def test_every_attempt_of_a_rerun_is_counted(self):
        asked = []

        def fetch(path):
            asked.append(path)
            if '/jobs' in path:
                return {'jobs': [{'name': 'a', 'run_attempt': 1, 'runner_name': 'r', 'created_at': '2026-11-28T12:00:00Z',
                                  'started_at': '2026-11-28T12:00:03Z', 'completed_at': '2026-11-28T12:10:00Z'},
                                 {'name': 'a', 'run_attempt': 2, 'runner_name': 'r', 'created_at': '2026-11-28T12:20:00Z',
                                  'started_at': '2026-11-28T12:20:02Z', 'completed_at': '2026-11-28T12:30:00Z'}]}
            return FakeApi([100])(path)
        jobs = cc.jobs_of('o/r', 7, fetch)
        self.assertEqual(len(jobs), 2)
        self.assertTrue(all('filter=all' in p for p in asked if '/jobs' in p))
        got, _ = cc.collect('o/r', 'w.yml', at(0) + cc.LOOKBACK, at(1000) + cc.LOOKBACK, fetch)
        self.assertEqual(sorted(j['attempt'] for j in got), [1, 2])

    def test_collect_checks_coverage_against_the_whole_range(self):
        api = FakeApi(range(0, 300, 10))
        api.jobs = lambda run: []
        fetch = lambda path: ({'jobs': []} if '/jobs' in path else api(path))  # noqa: E731
        jobs, coverage = cc.collect('o/r', 'w.yml', at(0) + cc.LOOKBACK, at(1000) + cc.LOOKBACK, fetch)
        self.assertEqual(jobs, [])
        self.assertEqual(coverage['runs'], coverage['expected'])


class ContentionTest(unittest.TestCase):
    def test_wait_and_percentiles(self):
        self.assertEqual(cc.wait(job(0, 3, 10)), 3)
        self.assertEqual(cc.percentile([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.9), 9)
        self.assertIsNone(cc.percentile([], 0.5))
        self.assertEqual(cc.describe([]), {'jobs': 0})

    def test_wait_samples_are_the_jobs_created_in_the_window(self):
        jobs = [job(-100, 5, 10), job(10, 7, 10), job(1000, 9, 10)]
        self.assertEqual([cc.wait(j) for j in cc.created_in(jobs, at(0), at(500))], [7])

    def test_a_job_from_before_the_window_still_occupies_a_runner_in_it(self):
        carry = job(-3600, 0, 7200)                      # created an hour before, runs until an hour after the start
        inside = [job(10, 0, 100), job(20, 0, 100)]
        self.assertEqual(cc.peak_running([carry] + inside, at(0), at(500)), 3)
        self.assertEqual(cc.peak_running(inside, at(0), at(500)), 2)
        self.assertEqual(cc.peak_running([carry], at(0), at(500)), 1)       # present at the start, no event inside
        self.assertEqual(cc.peak_running([carry] + inside, at(8000), at(9000)), 0)   # nothing left by then
        self.assertEqual(cc.peak_running([], at(0), at(1)), 0)

    def test_the_peak_outside_the_window_does_not_count(self):
        burst = [job(-500, 0, 100) for _ in range(5)]
        self.assertEqual(cc.peak_running(burst, at(0), at(100)), 0)

    def test_busy_counts_queued_and_running_jobs(self):
        ours = [job(0, 5, 100), job(10, 0, 20)]
        self.assertEqual(cc.busy_at(at(3), ours), 1)
        self.assertEqual(cc.busy_at(at(15), ours), 2)
        self.assertEqual(cc.busy_at(at(500), ours), 0)

    def test_occupancy_when_delayed_includes_carry_in_jobs(self):
        carry_zoo = [job(-5000, 0, 10000) for _ in range(3)]
        delayed = job(10, 100, 10)
        got = cc.running_when_delayed([job(-100, 0, 1000)], carry_zoo + [delayed], [delayed])
        self.assertEqual((got['jobs'], got['both_median'], got['zoo_median']), (1, 4, 3))

    def test_our_share_is_computed_per_delayed_job_not_from_medians(self):
        # three delayed zoo jobs: the zoo runs 10, 10, 2 jobs, ours 0, 10, 2: shares 0, 0.5, 0.5; but the
        # median of (both) minus the median of (zoo alone) is 10 - 10 = 0 (a share of 0) and misleads
        zoo, ours, delayed = [], [], []
        for k, (z, r) in enumerate([(10, 0), (10, 10), (2, 2)]):
            base = k * 10000
            zoo += [job(base - 5, 0, 100) for _ in range(z)]
            ours += [job(base - 5, 0, 100) for _ in range(r)]
            delayed.append(job(base, 100, 5))
        got = cc.running_when_delayed(ours, zoo + delayed, delayed)
        self.assertEqual(got['jobs'], 3)
        self.assertEqual(got['reborn_share_median'], 0.5)
        self.assertEqual(got['reborn_share_mean'], 0.333)
        self.assertEqual((got['both_median'], got['zoo_median'], got['reborn_median']), (10, 10, 2))
        self.assertIn('our share of the running jobs', cc.render(cc.contention(ours, zoo + delayed, at(-10), at(30000))))

    def test_a_default_report_assumes_no_cap(self):
        ours, zoo = [job(0, 2, 60)], [job(30, 120, 10), job(1000, 1, 10)]
        result = cc.contention(ours, zoo, at(-10), at(2000))
        self.assertNotIn('assumed_cap_scenario', result)
        self.assertNotIn('ASSUMED', cc.render(result))
        self.assertEqual(result['zoo_while_reborn_in_flight']['jobs'], 1)
        self.assertEqual(result['zoo_otherwise']['median_s'], 1.0)

    def test_a_scenario_is_labelled_and_attributes_delays(self):
        # 3 slots: the zoo holds 3 (a), a 4th zoo job waits behind its own; a 5th waits with 1 zoo + 2 of
        # ours running (b); a 6th waits with nothing of either side to blame (c)
        zoo = [job(0, 0, 1000) for _ in range(3)] + [job(10, 100, 10), job(2000, 0, 1000), job(2005, 90, 10), job(5000, 60, 10)]
        ours = [job(1990, 0, 1000), job(1991, 0, 1000)]
        result = cc.contention(ours, zoo, at(-1), at(6000), slots=3)
        delays = result['assumed_cap_scenario']['delays']
        self.assertEqual((delays['zoo']['jobs'], delays['reborn']['jobs'], delays['neither']['jobs']), (1, 1, 1))
        self.assertEqual(delays['reborn']['total_wait_h'], 0.03)
        text = cc.render(result)
        self.assertIn('ASSUMED-CAP SCENARIO, not a finding', text)

    def test_no_zoo_jobs_is_reported_not_an_error(self):
        result = cc.contention([job(0, 1, 5)], [], at(-1), at(100))
        self.assertIn('none', cc.render(result))

    def test_the_window_is_whole_days_or_the_last_n_days(self):
        args = argparse.Namespace(since='2026-11-23', until='2026-11-25', days=7)
        lo, hi = cc.window_of(args)
        self.assertEqual((cc.stamp(lo), cc.stamp(hi)), ('2026-11-23T00:00:00Z', '2026-11-26T00:00:00Z'))
        last_second = job(0, 1, 1)
        last_second['created'] = hi - datetime.timedelta(seconds=1)
        midnight = dict(last_second, created=hi)
        self.assertEqual(len(cc.created_in([last_second, midnight], lo, hi)), 1)     # 23:59:59 in, 00:00:00 out
        lo, hi = cc.window_of(argparse.Namespace(since=None, until=None, days=7), now=at(0))
        self.assertEqual(hi - lo, datetime.timedelta(days=7))


if __name__ == '__main__':
    unittest.main()
