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

package fixtures

import (
	"context"
	"errors"
	"log/slog"
	"runtime"
	"testing"
	"time"
)

func timeAfterArms(t *testing.T, done chan struct{}, release func()) {
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		t.Fatal("timeout")
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		release()
		t.Fatalf("timeout after %v", time.Second)
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		t.Error("timeout")
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		t.Errorf("timeout after %v", time.Second)
		return
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		t.FailNow()
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second): // The comment does not hide the arm.

		// Neither does this one.
		release()

		t.Fatal("timeout")
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(
		10 * time.Second,
	):
		t.Fatal("timeout")
	}
}

func timerArms(t *testing.T, done chan struct{}, unlock func()) {
	deadline := time.NewTimer(time.Second)
	defer deadline.Stop()
wait:
	for {
		select {
		case <-done:
			break wait
		// ruleid: wall-clock-wait-bound-go
		case <-deadline.C:
			unlock()
			t.Fatal("timeout")
		default:
			runtime.Gosched()
		}
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-deadline.C:
		t.Fatal("timeout")
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.NewTimer(time.Second).C:
		t.Fatal("timeout")
	}
}

func assignedChannels(t *testing.T, ready func() bool, done chan struct{}) {
	deadline := time.After(time.Second)
	for !ready() {
		select {
		// ruleid: wall-clock-wait-bound-go
		case <-deadline:
			t.Fatal("timeout")
		default:
			runtime.Gosched()
		}
	}
	expired := time.NewTimer(time.Second).C
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-expired:
		t.Fatal("timeout")
	}
}

func assignedReceives(t *testing.T, done chan struct{}) {
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case fired := <-time.After(time.Second):
		t.Fatalf("timeout at %v", fired)
	}
	timer := time.NewTimer(time.Second)
	var fired time.Time
	var open bool
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case fired, open = <-timer.C:
		t.Fatalf("timeout at %v, open %v", fired, open)
	}
	select {
	case <-done:
		t.Fatal("the event must not happen")
	// ok: wall-clock-wait-bound-go
	case fired := <-time.After(time.Millisecond):
		t.Log(fired)
	}
	probe := time.NewTimer(time.Millisecond)
	select {
	case <-done:
		t.Fatal("the event must not happen")
	// ok: wall-clock-wait-bound-go
	case fired, open = <-probe.C:
		t.Log(fired, open)
	}
}

type fixtureDriver struct {
	t *testing.T
}

func failureReceivers(
	d fixtureDriver, logger *slog.Logger, ready func() bool, done chan struct{},
) {
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		d.t.Fatalf("timeout after %v", time.Second)
	}
	select {
	case <-done:
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		logger.Error("still waiting")
	}
	deadline := time.Now().Add(time.Second)
	for !ready() {
		// ruleid: wall-clock-wait-bound-go
		if time.Now().After(deadline) {
			logger.Error("late")
			d.t.Fatal("timeout")
		}
		// ok: wall-clock-wait-bound-go
		if time.Now().After(deadline) {
			logger.Error("late")
		}
	}
}

func deadlineConditions(t *testing.T, ready func() bool, release func()) {
	deadline := time.Now().Add(time.Second)
	for !ready() {
		// ruleid: wall-clock-wait-bound-go
		if time.Now().After(deadline) {
			t.Fatal("timeout")
		}
	}
	for {
		if ready() {
			break
		}
		// ruleid: wall-clock-wait-bound-go
		if time.Now().After(deadline) {
			release()
			t.Errorf("timeout after %v", time.Second)
			return
		}
	}
	for {
		// ok: wall-clock-wait-bound-go
		if time.Now().After(deadline) {
			if ready() {
				t.Fatal("the event must not happen")
			}
			break
		}
	}
}

func boundLoops(t *testing.T, ready func() bool, release func()) {
	deadline := time.Now().Add(time.Second)
	// ruleid: wall-clock-wait-bound-go
	for !ready() && time.Now().Before(deadline) {
		runtime.Gosched()
	}
	if !ready() {
		t.Fatal("timeout")
	}
	// ruleid: wall-clock-wait-bound-go
	for !ready() && time.Now().Before(deadline) {
		time.Sleep(time.Millisecond)
	}
	if !ready() {
		release()
		t.FailNow()
	}
}

func failureOutsideTheTimerArm(t *testing.T, done chan struct{}) {
	select {
	case <-done:
		t.Fatal("the event must not happen")
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Millisecond):
	}
	probe := time.NewTimer(time.Millisecond)
	select {
	// ok: wall-clock-wait-bound-go
	case <-probe.C:
	case <-done:
		t.Error("the event must not happen")
	}
	select {
	// ok: wall-clock-wait-bound-go
	case <-probe.C:
	default:
		t.Fatal("the timer must have fired")
	}
	expired := time.After(time.Millisecond)
	select {
	// ok: wall-clock-wait-bound-go
	case <-expired:
	case <-done:
		t.Error("the event must not happen")
	}
	early := time.NewTimer(time.Millisecond).C
	select {
	// ok: wall-clock-wait-bound-go
	case <-early:
	case <-done:
		t.FailNow()
	}
	select {
	case <-done:
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Millisecond):
		// t.Fatal("commented out")
		t.Log(errors.New("quiet").Error())
	}
	t.Fatal("after the select")
}

func nestedSelects(t *testing.T, done, other chan struct{}, late func() bool) {
	select {
	case <-done:
		select {
		case <-other:
		// ruleid: wall-clock-wait-bound-go
		case <-time.After(time.Second):
			t.Fatal("timeout")
		}
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Millisecond):
		t.Log("quiet")
		select {
		case <-other:
			t.Fatal("the other event must not happen")
		default:
		}
	}
	select {
	case <-done:
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Millisecond):
		t.Log("quiet")
		if late() {
			t.Fatal("the event must not happen")
		}
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		select {
		case <-other:
		// ok: wall-clock-wait-bound-go
		case <-time.After(time.Millisecond):
		}
		t.Fatal("timeout")
	}
}

func adjacentSelects(t *testing.T, done chan struct{}) {
	select {
	case <-done:
	// ok: wall-clock-wait-bound-go
	case <-time.After(time.Millisecond):
	}
	select {
	case <-done:
	// ruleid: wall-clock-wait-bound-go
	case <-time.After(time.Second):
		t.Fatal("timeout")
	}
}

func otherChannels(ctx context.Context, t *testing.T, done chan struct{}) {
	timer := time.NewTimer(time.Second)
	ticker := time.NewTicker(time.Second)
	select {
	case <-timer.C:
	// ok: wall-clock-wait-bound-go
	case <-ticker.C:
		t.Fatal("tick")
	// ok: wall-clock-wait-bound-go
	case <-ctx.Done():
		t.Fatal("context")
	// ok: wall-clock-wait-bound-go
	case <-done:
		t.Fatal("the event must not happen")
	}
}

func probesAndLowerBounds(
	t *testing.T, ready, released, cleanupRan func() bool, idle time.Time,
) {
	deadline := time.Now().Add(time.Millisecond)
	// ok: wall-clock-wait-bound-go
	for !ready() && time.Now().Before(deadline) {
		time.Sleep(time.Microsecond)
	}
	if ready() {
		t.Fatal("the event must not happen")
	}
	// ok: wall-clock-wait-bound-go
	for !released() && time.Now().Before(deadline) {
		time.Sleep(time.Microsecond)
	}
	if !released() {
		if cleanupRan() {
			t.Fatal("cleanup ran while held")
		}
	}
	// ok: wall-clock-wait-bound-go
	for time.Now().Before(idle) {
		runtime.Gosched()
	}
	if !ready() {
		t.Fatal("the lane must be ready after the idle time")
	}
	// ok: wall-clock-wait-bound-go
	if time.Now().After(deadline) {
		t.Log(errors.New("late").Error())
	}
	// ok: wall-clock-wait-bound-go
	if time.Now().Before(deadline) {
		t.Fatal("returned before the deadline")
	}
}
