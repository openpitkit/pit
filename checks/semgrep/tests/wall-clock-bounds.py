# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.

# The reversed comparisons are fixtures.
# ruff: noqa: SIM300

import os
import time
from time import (
    monotonic,
    monotonic_ns,
    perf_counter,
    perf_counter_ns,
    thread_time,
    time_ns,
)


def direct_bounds(work, slow_case):
    started = monotonic()
    work()
    # ruleid: wall-clock-upper-bound-python
    assert monotonic() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert monotonic() - started <= 1
    # ruleid: wall-clock-upper-bound-python
    assert 1 > monotonic() - started
    # ruleid: wall-clock-upper-bound-python
    assert 1 >= monotonic() - started
    # ruleid: wall-clock-upper-bound-python
    assert monotonic() - started < 1, "too slow"
    # ruleid: wall-clock-upper-bound-python
    assert work() and monotonic() - started < 1
    if slow_case:
        # ruleid: wall-clock-upper-bound-python
        assert monotonic() - started < 1


def every_clock(started):
    # ruleid: wall-clock-upper-bound-python
    assert monotonic_ns() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert perf_counter() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert perf_counter_ns() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time_ns() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.monotonic() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.monotonic_ns() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.perf_counter() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.perf_counter_ns() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.time() - started < 1
    # ruleid: wall-clock-upper-bound-python
    assert time.time_ns() - started < 1


def bounds_through_a_variable(work, slow_case):
    started = time.perf_counter()
    work()
    elapsed = time.perf_counter() - started
    # ruleid: wall-clock-upper-bound-python
    assert elapsed < 1
    # ruleid: wall-clock-upper-bound-python
    assert elapsed <= 1
    # ruleid: wall-clock-upper-bound-python
    assert 1 > elapsed
    # ruleid: wall-clock-upper-bound-python
    assert 1 >= elapsed
    if slow_case:
        # ruleid: wall-clock-upper-bound-python
        assert elapsed < 1
    finished = time.perf_counter()
    # ruleid: wall-clock-upper-bound-python
    assert finished - started < 1


def chained_bounds(started):
    elapsed = monotonic() - started
    # ruleid: wall-clock-upper-bound-python
    assert 0 < elapsed < 1
    # ruleid: wall-clock-upper-bound-python
    assert 0 < elapsed <= 1
    # ruleid: wall-clock-upper-bound-python
    assert 0 <= elapsed < 1
    # ruleid: wall-clock-upper-bound-python
    assert 0 <= elapsed <= 1
    # ruleid: wall-clock-upper-bound-python
    assert 1 > elapsed > 0
    # ruleid: wall-clock-upper-bound-python
    assert 1 > elapsed >= 0
    # ruleid: wall-clock-upper-bound-python
    assert 1 >= elapsed > 0
    # ruleid: wall-clock-upper-bound-python
    assert 1 >= elapsed >= 0


def cpu_time(work):
    started = thread_time()
    work()
    # ok: wall-clock-upper-bound-python
    assert thread_time() - started < 1
    # ok: wall-clock-upper-bound-python
    assert time.thread_time() - started < 1
    elapsed = thread_time() - started
    # ok: wall-clock-upper-bound-python
    assert elapsed < 1


def reused_variable(work):
    elapsed = monotonic() - work()
    print(elapsed)
    elapsed = thread_time() - work()
    # ok: wall-clock-upper-bound-python
    assert elapsed < 1


def file_times(path, regenerate):
    now_ns = time.time_ns()
    os.utime(path, ns=(now_ns - 2_000_000_000, now_ns - 2_000_000_000))
    # ok: wall-clock-upper-bound-python
    assert path.stat().st_mtime_ns < now_ns
    # ok: wall-clock-upper-bound-python
    assert regenerate(path) < 2


def past_time_points(path, started):
    # ok: wall-clock-upper-bound-python
    assert time.time() - 60 < path.stat().st_mtime
    # ok: wall-clock-upper-bound-python
    assert time.time() - 1.5 <= path.stat().st_mtime
    # ok: wall-clock-upper-bound-python
    assert path.stat().st_mtime_ns > time_ns() - 2_000_000_000
    # ok: wall-clock-upper-bound-python
    assert path.stat().st_mtime >= time.time() - 24 * 60 * 60
    # ok: wall-clock-upper-bound-python
    assert 0 < time.time() - 1e-3 < path.stat().st_mtime
    whole = time.time() - 60
    # ok: wall-clock-upper-bound-python
    assert whole < time.time()
    fraction = monotonic() - 1.5
    # ok: wall-clock-upper-bound-python
    assert monotonic() > fraction
    nanoseconds = time_ns() - 2_000_000_000
    # ok: wall-clock-upper-bound-python
    assert nanoseconds <= time_ns()
    day = time.time() - 24 * 60 * 60
    # ok: wall-clock-upper-bound-python
    assert day < time.time()
    # ruleid: wall-clock-upper-bound-python
    assert time.time() - 1e-9 * started < 1


def deadlines(ready, budget, cap):
    start = monotonic()
    # ok: wall-clock-upper-bound-python
    while monotonic() - start < budget:
        if ready():
            break
    deadline = monotonic() + cap
    # ok: wall-clock-upper-bound-python
    while monotonic() < deadline:
        if ready():
            break
    # ok: wall-clock-upper-bound-python
    assert ready(monotonic() + cap)


def lower_bounds(started):
    # ok: wall-clock-upper-bound-python
    assert monotonic() - started >= 0.04
    # ok: wall-clock-upper-bound-python
    assert 0.04 <= monotonic() - started
    # ok: wall-clock-upper-bound-python
    assert not monotonic() - started < 0.04
    elapsed = monotonic() - started
    # ok: wall-clock-upper-bound-python
    assert elapsed > 0.04
    # ok: wall-clock-upper-bound-python
    assert 0.04 < elapsed
