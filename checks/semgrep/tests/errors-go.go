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
	"errors"
	"fmt"
)

func pushStatus(status int, err error) error {
	// ruleid: status-default-returns-unset-error
	switch status {
	case 0:
		return nil
	case 4:
		return errors.New("unknown instrument")
	default:
		return err
	}
}

func registerStatus(status int, err error) (int, error) {
	// ruleid: status-default-returns-unset-error
	switch status {
	case 0:
		return 1, nil
	default:
		return 0, err
	}
}

func registerStatusChecked(status int, err error) (int, error) {
	// ok: status-default-returns-unset-error
	switch status {
	case 0:
		return 1, nil
	case 5:
		return 0, err
	default:
		return 0, fmt.Errorf("register: unexpected status %d", status)
	}
}

func pushStatusChecked(status int, err error) error {
	// ok: status-default-returns-unset-error
	switch status {
	case 0:
		return nil
	case 5:
		return err
	default:
		return fmt.Errorf("push: unexpected status %d", status)
	}
}
