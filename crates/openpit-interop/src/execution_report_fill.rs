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

//! Runtime wrapper for the execution-report fill group.

use openpit::param::{MonetaryAmount, Trade, TradeAmount};
use openpit::pretrade::PreTradeLock;
use openpit::{
    HasExecutionReportFillFee, HasExecutionReportIsFinal, HasExecutionReportLastTrade,
    HasPreTradeLock, HasReservedAmountBefore, RequestFieldAccessError,
};

/// Populated execution-report fill group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulatedExecutionReportFill {
    /// Actual execution trade, or `None` if not yet filled.
    pub last_trade: Option<Trade>,
    /// Fee charged or rebated for this fill.
    pub fee: Option<MonetaryAmount>,
    /// Unconsumed amount before this report, in the original order unit.
    pub reserved_amount_before: Option<TradeAmount>,
    /// Order lock payload, if provided.
    pub lock: Option<PreTradeLock>,
    /// Whether this report closes the order's report stream.
    /// The order is filled, cancelled, or rejected.
    pub is_final: Option<bool>,
}

impl HasExecutionReportLastTrade for PopulatedExecutionReportFill {
    fn last_trade(&self) -> Result<Option<Trade>, RequestFieldAccessError> {
        Ok(self.last_trade)
    }
}

impl HasExecutionReportIsFinal for PopulatedExecutionReportFill {
    fn is_final(&self) -> Result<bool, RequestFieldAccessError> {
        self.is_final
            .ok_or_else(|| RequestFieldAccessError::new("fill.is_final"))
    }
}

impl HasExecutionReportFillFee for PopulatedExecutionReportFill {
    fn fill_fee(&self) -> Result<Option<MonetaryAmount>, RequestFieldAccessError> {
        Ok(self.fee.clone())
    }
}

impl HasReservedAmountBefore for PopulatedExecutionReportFill {
    fn reserved_amount_before(&self) -> Result<TradeAmount, RequestFieldAccessError> {
        self.reserved_amount_before
            .ok_or_else(|| RequestFieldAccessError::new("fill.reserved_amount_before"))
    }
}

impl HasPreTradeLock for PopulatedExecutionReportFill {
    fn lock(&self) -> Result<PreTradeLock, RequestFieldAccessError> {
        self.lock
            .clone()
            .ok_or_else(|| RequestFieldAccessError::new("fill.lock"))
    }
}

/// Runtime access to an execution report's fill group.
///
/// Use [`ExecutionReportFillAccess::Populated`] when the group is present,
/// [`ExecutionReportFillAccess::Absent`] when it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionReportFillAccess {
    /// The fill group is present.
    Populated(Box<PopulatedExecutionReportFill>),
    /// The fill group is absent.
    Absent,
}

impl HasExecutionReportLastTrade for ExecutionReportFillAccess {
    fn last_trade(&self) -> Result<Option<Trade>, RequestFieldAccessError> {
        match self {
            Self::Populated(f) => f.last_trade(),
            Self::Absent => Ok(None),
        }
    }
}

impl HasExecutionReportIsFinal for ExecutionReportFillAccess {
    fn is_final(&self) -> Result<bool, RequestFieldAccessError> {
        match self {
            Self::Populated(f) => f.is_final(),
            Self::Absent => Err(RequestFieldAccessError::new("fill.is_final")),
        }
    }
}

impl HasExecutionReportFillFee for ExecutionReportFillAccess {
    fn fill_fee(&self) -> Result<Option<MonetaryAmount>, RequestFieldAccessError> {
        match self {
            Self::Populated(f) => f.fill_fee(),
            Self::Absent => Ok(None),
        }
    }
}

impl HasReservedAmountBefore for ExecutionReportFillAccess {
    fn reserved_amount_before(&self) -> Result<TradeAmount, RequestFieldAccessError> {
        match self {
            Self::Populated(f) => f.reserved_amount_before(),
            Self::Absent => Err(RequestFieldAccessError::new("fill.reserved_amount_before")),
        }
    }
}

impl HasPreTradeLock for ExecutionReportFillAccess {
    fn lock(&self) -> Result<PreTradeLock, RequestFieldAccessError> {
        match self {
            Self::Populated(f) => f.lock(),
            Self::Absent => Err(RequestFieldAccessError::new("fill.lock")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn populated_returns_values() {
        let access = ExecutionReportFillAccess::Populated(Box::new(PopulatedExecutionReportFill {
            last_trade: None,
            fee: None,
            reserved_amount_before: Some(TradeAmount::Quantity(openpit::param::Quantity::ZERO)),
            lock: Some(PreTradeLock::new()),
            is_final: Some(true),
        }));
        assert_eq!(access.last_trade().unwrap(), None);
        assert_eq!(
            access.reserved_amount_before().unwrap(),
            TradeAmount::Quantity(openpit::param::Quantity::ZERO)
        );
        assert_eq!(access.lock().unwrap(), PreTradeLock::new());
        assert!(access.is_final().unwrap());
    }

    #[test]
    fn populated_without_is_final_returns_err() {
        let access = ExecutionReportFillAccess::Populated(Box::new(PopulatedExecutionReportFill {
            last_trade: None,
            fee: None,
            reserved_amount_before: Some(TradeAmount::Quantity(openpit::param::Quantity::ZERO)),
            lock: Some(PreTradeLock::new()),
            is_final: None,
        }));
        assert!(access.is_final().is_err());
    }

    #[test]
    fn populated_without_reserved_amount_before_returns_err() {
        let access = ExecutionReportFillAccess::Populated(Box::new(PopulatedExecutionReportFill {
            last_trade: None,
            fee: None,
            reserved_amount_before: None,
            lock: Some(PreTradeLock::new()),
            is_final: Some(true),
        }));
        assert!(access.reserved_amount_before().is_err());
    }

    #[test]
    fn populated_without_lock_returns_core_field_error() {
        let access = ExecutionReportFillAccess::Populated(Box::new(PopulatedExecutionReportFill {
            last_trade: None,
            fee: None,
            reserved_amount_before: Some(TradeAmount::Quantity(openpit::param::Quantity::ZERO)),
            lock: None,
            is_final: Some(true),
        }));

        assert_eq!(
            access
                .lock()
                .expect_err("missing lock must be rejected")
                .to_string(),
            "failed to access field 'fill.lock'"
        );
    }

    #[test]
    fn absent_last_trade_returns_none() {
        assert_eq!(
            ExecutionReportFillAccess::Absent.last_trade().unwrap(),
            None
        );
    }

    #[test]
    fn absent_fill_fee_returns_none() {
        assert_eq!(ExecutionReportFillAccess::Absent.fill_fee().unwrap(), None);
    }

    #[test]
    fn absent_is_final_returns_err() {
        assert!(ExecutionReportFillAccess::Absent.is_final().is_err());
    }

    #[test]
    fn absent_reserved_amount_before_returns_err() {
        assert!(ExecutionReportFillAccess::Absent
            .reserved_amount_before()
            .is_err());
    }

    #[test]
    fn absent_lock_returns_err() {
        assert!(ExecutionReportFillAccess::Absent.lock().is_err());
    }
}
