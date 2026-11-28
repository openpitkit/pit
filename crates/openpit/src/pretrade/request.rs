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

use std::marker::PhantomData;

use super::reject::{Reject, Rejects};
use super::reservation::PreTradeReservation;

/// Opaque deferred pre-trade capability produced by `start_pre_trade`.
///
/// Created by [`crate::Engine::start_pre_trade`] after start-stage policies
/// pass. Holds a single-use capability: once [`PreTradeRequest::execute`] is
/// called, the object is consumed and cannot be reused.
///
/// Only the engine and its policies can access the underlying order.
pub struct PreTradeRequest<Order> {
    reviews: Vec<Reject>,
    execute: Box<dyn FnOnce(Vec<Reject>) -> Result<PreTradeReservation, Rejects>>,
    marker: PhantomData<fn(Order)>,
}

impl<Order> std::fmt::Debug for PreTradeRequest<Order> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreTradeRequest").finish_non_exhaustive()
    }
}

impl<Order> PreTradeRequest<Order> {
    /// Returns the review marks collected by the start stage.
    ///
    /// Marks do not reject the request. Inspect the executed reservation's
    /// `reviews()` before sending the order: the main stage can add marks.
    pub fn reviews(&self) -> &[super::Reject] {
        &self.reviews
    }

    /// Executes deferred pre-trade checks.
    ///
    /// The call is single-use by type semantics because `self` is consumed.
    /// Start-stage marks move into the reservation, followed by main-stage
    /// marks. Without [`crate::EngineBuilder::with_order_review`], a main-stage
    /// mark with no effective reject makes the call return an engine reject.
    /// A start-stage [`super::RuleMode::ReviewWithoutHold`] skips the
    /// main stage after the blocked-account recheck. Inspect the reservation's
    /// `reviews()` before sending the order.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use openpit::param::{Asset, Price, Quantity, Side};
    /// use openpit::{Engine, Instrument};
    /// use openpit::OrderOperation;
    /// use openpit::param::TradeAmount;
    ///
    /// use openpit::pretrade::policies::OrderValidationPolicy;
    /// let engine = Engine::builder::<OrderOperation, (), ()>()
    ///     .no_sync()
    ///     .pre_trade(OrderValidationPolicy::new())
    ///     .build()?;
    /// let order = OrderOperation {
    ///     instrument: Instrument::new(
    ///         Asset::new("AAPL")?,
    ///         Asset::new("USD")?,
    ///     ),
    ///     account_id: openpit::param::AccountId::from_u64(99224416),
    ///     side: Side::Buy,
    ///     trade_amount: TradeAmount::Quantity(
    ///         Quantity::from_str("10")?
    ///     ),
    ///     price: Some(Price::from_str("185")?),
    /// };
    /// let request = engine.start_pre_trade(order)?;
    /// let mut reservation = request.execute()?;
    /// reservation.commit();
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Account blocks
    ///
    /// The blocked set is consulted again before main-stage policies run, so a
    /// block latched between the two stages rejects this request. While
    /// anything is blocked, an order whose account ID cannot be read is
    /// rejected too, because the engine cannot clear it against the blocked
    /// set.
    ///
    /// An effective main-stage reject with
    /// [`crate::pretrade::RejectScope::Account`] latches an account block.
    /// The block persists until it is
    /// lifted, so later requests for the account are rejected up front. The
    /// block is recorded only for a readable account: an unreadable one records
    /// nothing, since a rejected request created no exposure that would justify
    /// the global block. The order is rejected either way.
    ///
    /// # Errors
    ///
    /// Returns [`Rejects`] when the account is blocked or when any main-stage
    /// policy rejects the order. All policies run before returning. A
    /// review-mode instance whose marks-only result is discarded has its
    /// mutations rolled back immediately after its hook, before the next
    /// instance runs. Kept mutations are rolled back in reverse registration
    /// order at the end. If compensating a without-hold review fails, or
    /// rolling back a review-mode instance's mutations fails, returns an engine
    /// `SystemUnavailable` reject and raises the mutation-failure kill switch.
    /// Without [`crate::EngineBuilder::with_order_review`], a main stage whose
    /// policies return a review mark and no effective reject is rejected by the
    /// engine with [`crate::pretrade::RejectCode::MissingRequiredField`].
    pub fn execute(self) -> Result<PreTradeReservation, Rejects> {
        (self.execute)(self.reviews)
    }

    pub(crate) fn new(
        reviews: Vec<Reject>,
        execute: impl FnOnce(Vec<Reject>) -> Result<PreTradeReservation, Rejects> + 'static,
    ) -> Self {
        Self {
            reviews,
            execute: Box::new(execute),
            marker: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PreTradeRequest;
    use crate::pretrade::{PreTradeLock, PreTradeReservation};

    #[test]
    fn execute_passes_start_reviews_to_the_executor() {
        let mark = crate::pretrade::Reject::new(
            "ReviewPolicy",
            crate::pretrade::RejectScope::Order,
            crate::pretrade::RejectCode::Other,
            "review required",
            "start stage",
        )
        .with_mode(crate::pretrade::RuleMode::ReviewWithHold);
        let request = PreTradeRequest::<()>::new(vec![mark.clone()], |reviews| {
            Ok(PreTradeReservation::from_handle(
                Box::new(NoopReservationHandle),
                PreTradeLock::default(),
                Vec::new(),
                reviews,
            ))
        });

        assert_eq!(request.reviews(), std::slice::from_ref(&mark));
        let mut reservation = request.execute().expect("request execution must succeed");
        assert_eq!(reservation.reviews(), &[mark]);
        reservation.commit();
    }

    #[test]
    fn execute_can_finalize_returned_reservation_with_rollback() {
        let request = PreTradeRequest::<()>::new(Vec::new(), |reviews| {
            Ok(PreTradeReservation::from_handle(
                Box::new(NoopReservationHandle),
                PreTradeLock::default(),
                Vec::new(),
                reviews,
            ))
        });

        let mut reservation = request.execute().expect("request execution must succeed");
        reservation.rollback();
    }

    #[test]
    fn execute_propagates_the_main_stage_reject() {
        use crate::pretrade::{Reject, RejectCode, RejectScope};

        let reject = Reject::new(
            "test",
            RejectScope::Order,
            RejectCode::Other,
            "expected",
            "",
        );
        let expected = reject.clone();
        let request = PreTradeRequest::<()>::new(Vec::new(), move |reviews| {
            assert!(reviews.is_empty());
            Err(reject.into())
        });
        let Err(rejects) = request.execute() else {
            panic!("main stage must reject");
        };
        assert_eq!(rejects.into_vec(), vec![expected]);
    }

    #[test]
    fn debug_format_is_opaque() {
        let request = PreTradeRequest::<()>::new(Vec::new(), |reviews| {
            Ok(PreTradeReservation::from_handle(
                Box::new(NoopReservationHandle),
                PreTradeLock::default(),
                Vec::new(),
                reviews,
            ))
        });
        assert!(format!("{request:?}").contains("PreTradeRequest"));
        drop(request.execute());
    }

    struct NoopReservationHandle;

    impl crate::pretrade::reservation::ReservationHandle for NoopReservationHandle {
        fn commit(self: Box<Self>) {}

        fn rollback(self: Box<Self>) {}
    }
}
