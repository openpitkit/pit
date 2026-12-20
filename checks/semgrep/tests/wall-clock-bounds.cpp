// Copyright The Pit Project Owners. All rights reserved.
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
//
// Please see https://openpit.dev and the OWNERS file for details.

using Clock = std::chrono::steady_clock;

TEST(WallClock, DirectBounds) {
  const auto started = std::chrono::steady_clock::now();
  Work();
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(std::chrono::steady_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LE(std::chrono::steady_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  ASSERT_LT(std::chrono::steady_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  ASSERT_LE(std::chrono::steady_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_GT(500ms, std::chrono::steady_clock::now() - started);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_GE(500ms, std::chrono::steady_clock::now() - started);
  // ruleid: wall-clock-upper-bound-cpp
  ASSERT_GT(500ms, std::chrono::steady_clock::now() - started);
  // ruleid: wall-clock-upper-bound-cpp
  ASSERT_GE(500ms, std::chrono::steady_clock::now() - started);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(std::chrono::steady_clock::now() - started, 500ms) << "too slow";
}

TEST(WallClock, EveryClock) {
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(std::chrono::system_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(std::chrono::high_resolution_clock::now() - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - started, 500ms);
}

TEST(WallClock, BoundsThroughAVariable) {
  for (int iteration = 0; iteration < 16; ++iteration) {
    const auto started = std::chrono::steady_clock::now();
    EXPECT_THROW(Work(), std::runtime_error);
    const auto elapsed = std::chrono::steady_clock::now() - started;
    // ruleid: wall-clock-upper-bound-cpp
    EXPECT_LT(elapsed, std::chrono::milliseconds(500));
  }
  const auto started = Clock::now();
  const std::chrono::nanoseconds first = Clock::now() - started;
  // ruleid: wall-clock-upper-bound-cpp
  ASSERT_LE(first, 500ms);
  const std::chrono::nanoseconds second{Clock::now() - started};
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_GT(std::chrono::milliseconds(500), second);
  std::chrono::nanoseconds third{};
  third = Clock::now() - started;
  Log("a brace in a string: }", '}'); // and in a comment: }
  if (slowCase) {
    Report(third);
    // ruleid: wall-clock-upper-bound-cpp
    ASSERT_GE(std::min(500ms, cap), third);
  }
}

TEST(WallClock, GroupingParentheses) {
  const auto started = Clock::now();
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT((Clock::now() - started), 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_GT(500ms, (Clock::now() - started));
  const auto first = (Clock::now() - started);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(first, 500ms);
  const auto second = Clock::now() - started;
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LE((second), 500ms);
  const std::chrono::nanoseconds third{(Clock::now() - started)};
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_GE((500ms), ((third)));
  const auto fourth = (Clock::now() - started);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GT((Clock::now() - started), 50ms);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(50ms, (Clock::now() - started));
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GE((fourth), 50ms);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(50ms, (fourth));
}

TEST(WallClock, FieldsWithTheNameOfTheVariable) {
  const auto started = Clock::now();
  const auto total = Clock::now() - started;
  stats.total = total;
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(total, 500ms);
  const auto wait = Clock::now() - started;
  stats->wait = wait;
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(wait, 500ms);
  const auto pause = Clock::now() - started;
  Log(Report{.pause = pause});
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(pause, 500ms);
}

TEST(WallClock, FileTheParserRejects) {
  const auto started = Clock::now();
  for (const auto &[account, arrival] : lastArrival) {
    Work(account, arrival);
  }
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - started, 500ms);
}

TEST(WallClock, LowerBounds) {
  const auto started = Clock::now();
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GE(Clock::now() - started, 50ms);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(50ms, Clock::now() - started);
  const auto elapsed = Clock::now() - started;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GE(elapsed, 50ms);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(50ms, elapsed);
}

TEST(WallClock, Deadlines) {
  const auto start = Clock::now();
  // ok: wall-clock-upper-bound-cpp
  while (Clock::now() - start < 5s) {
    Poll();
  }
  const auto deadline = Clock::now() + 5s;
  // ok: wall-clock-upper-bound-cpp
  while (Clock::now() < deadline) {
    Poll();
  }
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now(), deadline);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_TRUE(Stop(Clock::now() + 5s));
}

TEST(WallClock, PastTimePoints) {
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - 1s, Clock::now());
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LE(Clock::now() - 500ms, Clock::now());
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Ticks::now() - 60, Ticks::now());
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Ticks::now() - 1.5, Ticks::now());
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GT(Clock::now(), Clock::now() - std::chrono::seconds(1));
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GE(Clock::now(), (Clock::now() - std::chrono::milliseconds{500}));
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - std::chrono::duration<double>(1.5), Clock::now());
  const auto suffixed = Clock::now() - 1s;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(suffixed, Clock::now());
  const auto separated = Clock::now() - 1'500ms;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GT(Clock::now(), separated);
  const auto whole = Ticks::now() - 60;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(whole, Ticks::now());
  const auto fraction{Ticks::now() - 1.5};
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(fraction, Ticks::now());
  const auto constructed = Clock::now() - std::chrono::seconds(1);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(constructed, Clock::now());
  const auto cast = Clock::now() - std::chrono::duration<double>{1.5};
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(cast, Clock::now());
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - 1s - started, 500ms);
  // ruleid: wall-clock-upper-bound-cpp
  EXPECT_LT(Clock::now() - secondsAtStart, 500ms);
}

TEST(WallClock, OtherValues) {
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(snapshot.wallEnd - snapshot.wallStart, 500ms);
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(Remaining() - reserve, 500ms);
  // ok: wall-clock-upper-bound-cpp
  // EXPECT_LT(Clock::now() - started, 500ms);
}

TEST(WallClock, CommentedOutBounds) {
  const auto line = Clock::now() - started;
  // ok: wall-clock-upper-bound-cpp
  // EXPECT_LT(line, 500ms);
  Report(line);
  const auto block = Clock::now() - started;
  // ok: wall-clock-upper-bound-cpp
  /* EXPECT_LT(block, 500ms); */
  Report(block);
}

TEST(WallClock, CommentsBetweenABlockCommentPair) {
  auto elapsed = Clock::now() - started;
  /* The wall time is only logged. */
  Report(elapsed);
  elapsed = CpuTime() - startedCpu;
  /* The CPU time is bounded. */
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(elapsed, 500ms);
}

// A comment that gives characters back makes this test take exponential time.
TEST(WallClock, LongCommentsAfterALowerBound) {
  const auto elapsed = Clock::now() - started;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_GE(elapsed, 50ms);
  // The worker sleeps until its deadline, so the measured time is never shorter
  // than the pause it was asked for; it can be longer by any amount, because
  // the scheduler decides when the thread runs again after the pause has
  // passed, and a loaded machine can hold it back for as long as the other
  // processes need the processor. That is why the test states the lower bound
  // alone and leaves the upper one to the timeout of the test runner, which
  // reports a hang as a hang.
  Report("done");
}

TEST(WallClock, ReusedName) {
  auto elapsed = Clock::now() - started;
  Report(elapsed);
  elapsed = CpuTime() - startedCpu;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(elapsed, 500ms);
  {
    const auto measured = Clock::now() - started;
    Report(measured);
  }
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(measured, 500ms);
  stats.total = Clock::now() - started;
  // ok: wall-clock-upper-bound-cpp
  EXPECT_LT(total, 500ms);
}
