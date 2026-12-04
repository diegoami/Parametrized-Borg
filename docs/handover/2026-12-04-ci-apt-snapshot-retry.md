## 2026-12-04: The CI image retries its apt snapshot step (owner request, follows #1717)

The `image` job of `ci.yml` failed on `track-p` (`4e42236e`, run
47356189574) and on PR #1747 (runs 47375411430 and 47379345961):
`apt-get update --snapshot` exited 100 because `snapshot.ubuntu.com`
answered 502/503 or timed out for some indexes (probed on 2026-12-04: of
five requests to one index, two returned 200 and three failed). A failed
`image` job skips `rust` and the engine jobs and fails the aggregators,
whatever the PR changes, and since no image has built yet there is no layer
cache to fall back on.

### What was done

- `ci/Dockerfile`: the snapshot update and install run as one unit in a
  loop of six attempts with pauses of 20 to 100 seconds, plus
  `-o Acquire::Retries=3`; the bootstrap install gets the same apt option.
  Commands, package lists and pins are unchanged (`ccache` included), so
  the image is the same one whenever it succeeds. The Dockerfile's hash is
  the image tag, so the tag changes once.
- `ci/README.md` says so where the snapshot pin is described.

### How it was checked

The step's shell text was extracted and run against a stub `apt-get` that
fails twice and then succeeds (it retried, then ran the compiler links). The
real image was not built here: the mirror is the thing that is flaky.

### What is left

- Nothing is verified until the `image` job of this PR builds the image. If
  the mirror stays down for the loop's whole span (about ten minutes), the
  job still fails; re-run it then.
- PRs already open on `track-p` (#1747) need `track-p` merged in to get the
  fix; their own files do not change.
- Owner decision, not taken: a fallback to `archive.ubuntu.com` (HTTP, not
  pinned by instant) would survive a long outage but would break the
  image's pin to one instant; not done.
