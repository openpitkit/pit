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

fn required_messages(rx: &Receiver<(i32, i32)>, limit: Duration) {
    // ruleid: wall-clock-wait-bound-rust
    rx.recv_timeout(limit).expect("the message must arrive");
    // ruleid: wall-clock-wait-bound-rust
    rx.recv_timeout(limit).unwrap();
    // ruleid: wall-clock-wait-bound-rust
    assert_eq!(rx.recv_timeout(limit).unwrap(), (1, 2));
}

fn multiline_chains(second_observer_rx: &Receiver<(i32, i32)>) {
    // ruleid: wall-clock-wait-bound-rust
    second_observer_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("second observer must run last");
    assert_eq!(
        // ruleid: wall-clock-wait-bound-rust
        second_observer_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("second observer must run last"),
        (1, 2)
    );
    // ruleid: wall-clock-wait-bound-rust
    assert!(second_observer_rx
        .recv_timeout(Duration::from_millis(1_500))
        .is_ok());
    // ok: wall-clock-wait-bound-rust
    assert!(second_observer_rx
        .recv_timeout(Duration::from_millis(50))
        .is_err());
}

fn asserted_arrivals(rx: &Receiver<i32>, limit: Duration) {
    // ruleid: wall-clock-wait-bound-rust
    assert!(rx.recv_timeout(limit).is_ok());
    // ruleid: wall-clock-wait-bound-rust
    assert!(rx.recv_timeout(limit).is_ok(), "the message must arrive");
    // ruleid: wall-clock-wait-bound-rust
    assert_eq!(rx.recv_timeout(limit).is_ok(), true);
}

fn probes(rx: &Receiver<i32>, limit: Duration, expect_timeout: bool) {
    // ok: wall-clock-wait-bound-rust
    assert!(rx.recv_timeout(limit).is_err());
    // ok: wall-clock-wait-bound-rust
    assert!(!rx.recv_timeout(limit).is_ok());
    // ok: wall-clock-wait-bound-rust
    assert!(rx.recv_timeout(limit).is_ok() == false);
    // ok: wall-clock-wait-bound-rust
    assert_eq!(rx.recv_timeout(limit).is_ok(), false);
    // ok: wall-clock-wait-bound-rust
    assert_eq!(rx.recv_timeout(limit).is_ok(), true ^ expect_timeout);
    // ok: wall-clock-wait-bound-rust
    rx.recv_timeout(limit).expect_err("no message may arrive");
    // ok: wall-clock-wait-bound-rust
    rx.recv_timeout(limit).unwrap_err();
    // ok: wall-clock-wait-bound-rust
    let arrived = rx.recv_timeout(limit).is_ok();
}

fn unbounded_waits(rx: &Receiver<i32>) {
    // ok: wall-clock-wait-bound-rust
    rx.recv().expect("the message must arrive");
    // ok: wall-clock-wait-bound-rust
    assert_eq!(rx.recv().unwrap(), 1);
}

fn text(rx: &Receiver<i32>, limit: Duration) {
    let quote = '"';
    // ok: wall-clock-wait-bound-rust
    // rx.recv_timeout(limit).unwrap();
    // ok: wall-clock-wait-bound-rust
    /* rx.recv_timeout(limit).unwrap(); */
    // ok: wall-clock-wait-bound-rust
    let code = "rx.recv_timeout(limit).unwrap()";
    // ok: wall-clock-wait-bound-rust
    let raw = r#"" rx.recv_timeout(limit).unwrap()"#;
    // ruleid: wall-clock-wait-bound-rust
    rx.recv_timeout(limit).unwrap();
}
