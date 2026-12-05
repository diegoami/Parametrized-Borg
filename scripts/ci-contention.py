#!/usr/bin/env python3
"""Runner contention between Parametrized-Borg's CI and borg-zoo's runs (#1437).

Both repositories share the owner's concurrent Actions job slots. A job waits
for a runner from `created_at` to `started_at`. This reads those times for
Parametrized-Borg's `ci.yml` runs and borg-zoo's `compare.yml` runs and reports,
for a window of time:

- the wait (median, 90th percentile, longest) of the jobs *created in* the
  window, for each side;
- the occupancy: the most jobs running at once in the window (both sides, and
  the zoo's), counting jobs of runs created before the window that were still
  running when it began (carry-in);
- how many jobs were running when a delayed (over 30 s) zoo job was created,
  both sides and the zoo's alone;
- only with --slots N, and labelled as an assumed-cap scenario: the delayed
  zoo jobs split by whether the zoo's own jobs, or ours on top of them, filled
  N slots at that moment. The cap is not known (36 jobs have run at once, not
  20), so no default is assumed.

    python3 scripts/ci-contention.py [--days 7 | --since 2026-11-26 [--until 2026-11-27]]
                                     [--slots N] [--json]

The window is [--since 00:00 UTC, the midnight after --until), end exclusive, or the last --days days.
The runs listing returns at most 1,000 runs per query, so the window is split
into smaller time ranges until each fits, and the number of runs collected
must equal the number GitHub reports for the whole window, or the script
stops without a report.

Read only; needs the gh CLI (public repositories). Decision rule (#1437): see
docs/handover/2026-11-28-1437-ci-contention.md.
"""
import argparse
import datetime
import json
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

REBORN = ('diegoami/Parametrized-Borg', 'ci.yml')
ZOO = ('diegoami/borg-zoo', 'compare.yml')
LOOKBACK = datetime.timedelta(hours=24)   # runs created this long before the window can still hold runners in it
CAP = 1000                                # GitHub's limit on the runs one query can return
SAFE = 900                                # split a range that reports more than this many runs
THRESHOLD = 30.0                          # seconds of wait that count as delayed


def parse_time(text):
    return datetime.datetime.fromisoformat(text.replace('Z', '+00:00')) if text else None


def stamp(moment):
    return moment.astimezone(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def gh(path):
    done = subprocess.run(['gh', 'api', path], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f'gh api {path}: {done.stderr.strip()}')
    return json.loads(done.stdout)


def runs_url(repo, workflow, lo, hi, page, per_page):
    window = f'{stamp(lo)}..{stamp(hi)}'.replace(':', '%3A')
    return f'repos/{repo}/actions/workflows/{workflow}/runs?per_page={per_page}&page={page}&created={window}'


def count_runs(repo, workflow, lo, hi, fetch=gh):
    """How many runs GitHub says were created in [lo, hi] (both inclusive)."""
    return fetch(runs_url(repo, workflow, lo, hi, 1, 1)).get('total_count', 0)


def list_runs(repo, workflow, lo, hi, fetch=gh, cap=SAFE):
    """Every run created in [lo, hi], by splitting the range until each query reports at most `cap`
    runs (the API returns no more than 1,000 per query, and silently nothing past that), then
    paging each. {run id: run}."""
    total = count_runs(repo, workflow, lo, hi, fetch)
    if total == 0:
        return {}
    if total > cap:
        if hi - lo <= datetime.timedelta(seconds=1):
            raise SystemExit(f'{total} runs in one second ({stamp(lo)}): cannot split further')
        mid = lo + (hi - lo) / 2
        mid = mid.replace(microsecond=0)
        first = list_runs(repo, workflow, lo, mid, fetch, cap)
        second = list_runs(repo, workflow, mid + datetime.timedelta(seconds=1), hi, fetch, cap)
        return {**first, **second}
    out, page = {}, 1
    while True:
        batch = fetch(runs_url(repo, workflow, lo, hi, page, 100)).get('workflow_runs', [])
        out.update({run['id']: run for run in batch})
        if len(batch) < 100:
            break
        page += 1
    if len(out) != total:
        raise SystemExit(f'{repo} {workflow} {stamp(lo)}..{stamp(hi)}: GitHub reports {total} runs, {len(out)} collected')
    return out


def jobs_of(repo, run_id, fetch=gh):
    """Every job of a run, of every attempt (`filter=all`: the endpoint's default is the latest attempt,
    and an earlier attempt's jobs held runners too)."""
    out, page = [], 1
    while True:
        batch = fetch(f'repos/{repo}/actions/runs/{run_id}/jobs?filter=all&per_page=100&page={page}').get('jobs', [])
        out += batch
        if len(batch) < 100:
            return out
        page += 1


def collect(repo, workflow, lo, hi, fetch=gh):
    """[{created, started, completed, name, run, branch}] of the jobs that held a runner, of every run created
    in [lo - LOOKBACK, hi]. Verified complete: the runs collected equal GitHub's count for the whole range."""
    start = lo - LOOKBACK
    runs = list_runs(repo, workflow, start, hi, fetch)
    expected = count_runs(repo, workflow, start, hi, fetch)
    if len(runs) != expected:
        raise SystemExit(f'{repo} {workflow}: GitHub reports {expected} runs for {stamp(start)}..{stamp(hi)}, '
                         f'{len(runs)} collected; the window is not covered')
    with ThreadPoolExecutor(8) as pool:
        listed = list(pool.map(lambda run: (run, jobs_of(repo, run['id'], fetch)), runs.values()))
    jobs = []
    for run, run_jobs in listed:
        for job in run_jobs:
            created, started = parse_time(job.get('created_at')), parse_time(job.get('started_at'))
            if job.get('conclusion') == 'skipped' or not created or not started or not job.get('runner_name'):
                continue  # never took a runner
            jobs.append({'created': created, 'started': started, 'completed': parse_time(job.get('completed_at')),
                         'name': job['name'], 'run': run['id'], 'attempt': job.get('run_attempt', 1),
                         'branch': run.get('head_branch')})
    return jobs, {'runs': len(runs), 'expected': expected}


def wait(job):
    return max(0.0, (job['started'] - job['created']).total_seconds())


def created_in(jobs, lo, hi):
    """The jobs created in [lo, hi): the wait samples of the window."""
    return [j for j in jobs if lo <= j['created'] < hi]


def busy_at(moment, jobs):
    """How many of `jobs` were queued or running at `moment`."""
    return sum(1 for j in jobs if j['created'] <= moment and (j['completed'] is None or moment < j['completed']))


def running_at(moment, jobs):
    """How many of `jobs` held a runner at `moment`."""
    return sum(1 for j in jobs if j['started'] <= moment and (j['completed'] is None or moment < j['completed']))


def peak_running(jobs, lo=None, hi=None):
    """The most jobs of `jobs` that held a runner at once, within [lo, hi) when given: a job that
    began before `lo` and still runs counts from `lo`."""
    edges = sorted([(j['started'], 1) for j in jobs] + [(j['completed'], -1) for j in jobs if j['completed']],
                   key=lambda e: (e[0], e[1]))
    level = peak = 0
    for moment, step in edges:
        if hi is not None and moment >= hi:
            break
        level += step
        if lo is None or moment >= lo:
            peak = max(peak, level)
    if lo is not None:
        peak = max(peak, running_at(lo, jobs))
    return peak


def percentile(values, q):
    values = sorted(values)
    if not values:
        return None
    return values[min(len(values) - 1, int(round(q * (len(values) - 1))))]


def describe(waits):
    if not waits:
        return {'jobs': 0}
    return {'jobs': len(waits), 'median_s': round(statistics.median(waits), 1),
            'p90_s': round(percentile(waits, 0.9), 1), 'max_s': round(max(waits), 1)}


def running_when_delayed(reborn, zoo, zoo_samples, threshold=THRESHOLD):
    """For the zoo jobs of the window that waited over `threshold` s, at the moment each was created: the
    jobs running on both sides, the zoo's alone, ours, and **our share** of those running (ours / both),
    summarised over the delayed jobs. The share is computed for each job and then summarised: the median
    of a difference is not the difference of medians. `reborn` and `zoo` are every job, carry-in included."""
    both, alone, ours, share = [], [], [], []
    for job in zoo_samples:
        if wait(job) > threshold:
            mine, ours_now = running_at(job['created'], zoo), running_at(job['created'], reborn)
            alone.append(mine)
            ours.append(ours_now)
            both.append(mine + ours_now)
            share.append(ours_now / (mine + ours_now) if mine + ours_now else 0.0)
    return {'jobs': len(both),
            'both_median': percentile(both, 0.5), 'both_p90': percentile(both, 0.9),
            'zoo_median': percentile(alone, 0.5), 'zoo_p90': percentile(alone, 0.9),
            'reborn_median': percentile(ours, 0.5), 'reborn_p90': percentile(ours, 0.9),
            'reborn_share_median': None if not share else round(percentile(share, 0.5), 3),
            'reborn_share_p90': None if not share else round(percentile(share, 0.9), 3),
            'reborn_share_mean': None if not share else round(statistics.mean(share), 3)}


def attribute_delays(reborn, zoo, zoo_samples, slots, threshold=THRESHOLD):
    """ASSUMING `slots` concurrent slots: why each delayed zoo job of the window waited, from the runners
    each side held when it was created. 'zoo' the zoo's own running jobs filled every slot; 'reborn' the
    zoo alone would have fitted but its jobs plus ours did not; 'neither' neither side filled them (the
    wait has another cause: a matrix max-parallel, other workflows or repositories). A scenario, not a
    finding: the real cap is unknown."""
    out = {'zoo': [], 'reborn': [], 'neither': []}
    for job in zoo_samples:
        if wait(job) <= threshold:
            continue
        mine, ours = running_at(job['created'], zoo), running_at(job['created'], reborn)
        out['zoo' if mine >= slots else 'reborn' if mine + ours >= slots else 'neither'].append(wait(job))
    return {k: {'jobs': len(v), 'total_wait_h': round(sum(v) / 3600, 2)} for k, v in out.items()}


def contention(reborn, zoo, lo, hi, slots=None):
    """`reborn` and `zoo` are every job collected (runs from LOOKBACK before the window included); the wait
    samples are the jobs created in [lo, hi)."""
    r_in, z_in = created_in(reborn, lo, hi), created_in(zoo, lo, hi)
    during = [wait(j) for j in z_in if busy_at(j['created'], reborn)]
    apart = [wait(j) for j in z_in if not busy_at(j['created'], reborn)]
    result = {'window': [stamp(lo), stamp(hi)],
              'reborn_ci': describe([wait(j) for j in r_in]), 'zoo': describe([wait(j) for j in z_in]),
              'zoo_while_reborn_in_flight': describe(during), 'zoo_otherwise': describe(apart),
              'peak_running_both': peak_running(reborn + zoo, lo, hi), 'peak_running_zoo': peak_running(zoo, lo, hi),
              'running_when_zoo_delayed': running_when_delayed(reborn, zoo, z_in)}
    if slots is not None:
        result['assumed_cap_scenario'] = {'slots': slots, 'delays': attribute_delays(reborn, zoo, z_in, slots)}
    return result


def render(result, coverage=None):
    lines = [f'Runner contention, jobs created {result["window"][0]} to {result["window"][1]} (wait = created_at to started_at)', '']
    if coverage:
        lines += [f'runs collected (from {LOOKBACK} before the window, so carry-in jobs count): '
                  + ', '.join(f'{name} {c["runs"]} of {c["expected"]}' for name, c in coverage.items()), '']
    for key, label in (('reborn_ci', 'Parametrized-Borg ci.yml jobs'), ('zoo', 'borg-zoo compare.yml jobs'),
                       ('zoo_while_reborn_in_flight', '  zoo jobs created while a Parametrized-Borg CI job was in flight'),
                       ('zoo_otherwise', '  zoo jobs created otherwise')):
        d = result[key]
        lines.append(f'{label}: ' + ('none' if not d['jobs'] else
                                     f'{d["jobs"]} jobs, median {d["median_s"]} s, p90 {d["p90_s"]} s, max {d["max_s"]} s'))
    lines.append(f'most jobs running at once in the window: {result["peak_running_both"]} (the zoo\'s alone: {result["peak_running_zoo"]}); '
                 'a lower bound of the slot count, counting these two workflows only')
    d = result['running_when_zoo_delayed']
    lines.append(f'jobs running when a delayed (over {THRESHOLD:.0f} s) zoo job was created: both sides median {d["both_median"]}, '
                 f'p90 {d["both_p90"]}; the zoo alone median {d["zoo_median"]}, p90 {d["zoo_p90"]}; ours median {d["reborn_median"]}, '
                 f'p90 {d["reborn_p90"]} ({d["jobs"]} jobs)')
    lines.append(f'our share of the running jobs at those moments (per delayed job, then summarised): median {d["reborn_share_median"]}, '
                 f'mean {d["reborn_share_mean"]}, p90 {d["reborn_share_p90"]}')
    if 'assumed_cap_scenario' in result:
        s = result['assumed_cap_scenario']
        lines += ['', f'ASSUMED-CAP SCENARIO, not a finding: if there were {s["slots"]} slots, the delayed zoo jobs waited because',
                  *(f'  {cause}: {d["jobs"]} jobs, {d["total_wait_h"]} job-hours waited' for cause, d in s['delays'].items())]
    return '\n'.join(lines)


def window_of(args, now=None):
    now = now or datetime.datetime.now(datetime.timezone.utc)
    day = lambda text: datetime.datetime.fromisoformat(text).replace(tzinfo=datetime.timezone.utc)  # noqa: E731
    if args.since:
        return day(args.since), day(args.until or args.since) + datetime.timedelta(days=1)   # the next midnight, exclusive
    return now - datetime.timedelta(days=args.days), now


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--days', type=int, default=7)
    p.add_argument('--since', help='first day, YYYY-MM-DD (instead of --days)')
    p.add_argument('--until', help='last day, YYYY-MM-DD (with --since)')
    p.add_argument('--json', action='store_true')
    p.add_argument('--slots', type=int, default=None,
                   help='also show the delays attributed under an ASSUMED cap of N slots (a scenario; none by default)')
    args = p.parse_args(argv)
    lo, hi = window_of(args)
    r_jobs, r_cov = collect(*REBORN, lo, hi)
    z_jobs, z_cov = collect(*ZOO, lo, hi)
    result = contention(r_jobs, z_jobs, lo, hi, args.slots)
    coverage = {'Parametrized-Borg ci.yml': r_cov, 'borg-zoo compare.yml': z_cov}
    print(json.dumps({**result, 'coverage': coverage}, indent=2) if args.json else render(result, coverage))
    return 0


if __name__ == '__main__':
    sys.exit(main())
