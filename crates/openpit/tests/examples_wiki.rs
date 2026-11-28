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

use openpit::param::{AccountId, Asset, Fee, Pnl, Price, Quantity, Side, TradeAmount};
use openpit::pretrade::policies::OrderValidationPolicy;
use openpit::pretrade::{
    AccountBlock, PolicyAccountAdjustmentResult, PreTradePolicy, RejectCode, Rejects,
};
use openpit::{
    AccountAdjustmentContext, Engine, ExecutionReportOperation, FinancialImpact, Instrument,
    Mutations, OrderOperation, WithExecutionReportOperation, WithFinancialImpact,
};

// Mirrors public Rust examples from:
// - https://wiki.openpit.dev/Account-Adjustments/
// - https://wiki.openpit.dev/Account-Blocking/
// - https://wiki.openpit.dev/Account-Groups/
// - https://wiki.openpit.dev/Balance-Reconciliation/
// - https://wiki.openpit.dev/Domain-Types/
// - https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
// - https://wiki.openpit.dev/Getting-Started/
// - https://wiki.openpit.dev/Non-Mutating-Dry-Run/
// - https://wiki.openpit.dev/Policies/
// - https://wiki.openpit.dev/Policy-API/
// - https://wiki.openpit.dev/Pre-trade-Pipeline/
// - https://wiki.openpit.dev/Pre-Trade-Lock/
// - https://wiki.openpit.dev/Review-Mode/
// - https://wiki.openpit.dev/Review-Rules/
// - https://wiki.openpit.dev/Spot-Funds/
// - https://wiki.openpit.dev/Storage/
// If this file changes, update every linked documentation snippet.

type PitExecutionReport = WithExecutionReportOperation<WithFinancialImpact<()>>;

// Source: https://wiki.openpit.dev/Review-Mode/#rust
// Keep this example in sync with the matching wiki example.
mod review_mode_example {
    use std::cell::Cell;

    use openpit::param::{AccountId, Asset, Price, Quantity, Side, TradeAmount};
    use openpit::pretrade::{
        PolicyPreTradeResult, PreTradeContext, PreTradePolicy, Reject, RejectCode, RejectScope,
        Rejects, RuleMode,
    };
    use openpit::storage::NoLocking;
    use openpit::{
        Engine, Instrument, LocalSync, Mutations, OrderOperation, OrderReview, PolicyInstance,
        WithOrderReview,
    };

    type ReviewOrder = WithOrderReview<OrderOperation>;

    struct ApprovalPolicy;

    impl PreTradePolicy<ReviewOrder, (), (), LocalSync> for ApprovalPolicy {
        fn name(&self) -> &str {
            "ApprovalPolicy"
        }

        fn perform_pre_trade_check(
            &self,
            _ctx: &PreTradeContext<NoLocking>,
            _order: &ReviewOrder,
            _mutations: &mut Mutations,
        ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
            Err(Reject::new(
                self.name(),
                RejectScope::Order,
                RejectCode::ComplianceRestriction,
                "approval required",
                "obtain a human decision before sending",
            )
            .into())
        }
    }

    fn main() -> Result<(), Box<dyn std::error::Error>> {
        let engine = Engine::builder::<ReviewOrder, (), ()>()
            .with_order_review()
            .no_sync()
            .pre_trade_instance(
                ApprovalPolicy,
                PolicyInstance {
                    name: Some("approval".to_owned()),
                    mode: RuleMode::ReviewWithoutHold,
                },
            )
            .build()?;

        let mut order = ReviewOrder {
            inner: OrderOperation {
                instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
                account_id: AccountId::from_u64(99224416),
                side: Side::Buy,
                trade_amount: TradeAmount::Quantity(Quantity::from_str("10")?),
                price: Some(Price::from_str("25")?),
            },
            review: OrderReview {
                confirmed: false,
                already_held: false,
            },
        };

        let sent = Cell::new(0);
        let run = |order| -> Result<Vec<Reject>, Rejects> {
            let mut reservation = engine.execute_pre_trade(order)?;
            let reviews = reservation.reviews().to_vec();
            if !reviews.is_empty() {
                reservation.commit();
                return Ok(reviews);
            }

            // Stand-in for a successful venue send.
            sent.set(sent.get() + 1);
            reservation.commit();
            Ok(reviews)
        };

        let reviews = run(order.clone())?;
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].mode, RuleMode::ReviewWithoutHold);
        assert_eq!(sent.get(), 0);

        // A human approved the same order.
        order.review.confirmed = true;
        let confirmed_reviews = run(order)?;
        assert!(confirmed_reviews.is_empty());
        assert_eq!(sent.get(), 1);
        Ok(())
    }

    #[test]
    fn example_wiki_review_mode() -> Result<(), Box<dyn std::error::Error>> {
        main()
    }
}

#[test]
fn example_wiki_review_rules() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Review-Rules/#rust
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountGroupId, AccountId, Asset, Price, Quantity, Side, TradeAmount};
    use openpit::pretrade::policies::{
        ReviewRuleAccountGroupRule, ReviewRuleAccountRule, ReviewRuleInstruments, ReviewRulePolicy,
        ReviewRuleSettings,
    };
    use openpit::pretrade::{RejectCode, RuleMode};
    use openpit::{
        Engine, Instrument, OrderOperation, OrderReview, PolicyInstance, WithOrderReview,
    };

    fn main() -> Result<(), Box<dyn std::error::Error>> {
        let group = AccountGroupId::from_u32(7)?;
        let new_client = AccountId::from_u64(1001);
        let restricted = AccountId::from_u64(1002);
        let usd = Asset::new("USD")?;
        let aapl = Instrument::new(Asset::new("AAPL")?, usd.clone());
        let msft = Instrument::new(Asset::new("MSFT")?, usd.clone());
        let tsla = Instrument::new(Asset::new("TSLA")?, usd);
        let client_rules = ReviewRuleSettings::new(
            None,
            [ReviewRuleAccountGroupRule {
                account_group_id: group,
                instruments: ReviewRuleInstruments::All,
            }],
            [],
        )?;
        let instrument_rules = ReviewRuleSettings::new(
            None,
            [],
            [ReviewRuleAccountRule {
                account_id: restricted,
                instruments: ReviewRuleInstruments::Exact(vec![msft.clone()]),
            }],
        )?;

        let engine = Engine::builder::<WithOrderReview<OrderOperation>, (), ()>()
            .with_order_review()
            .no_sync()
            .pre_trade_instance(
                ReviewRulePolicy::new(client_rules),
                PolicyInstance {
                    name: Some("new-clients-review".to_owned()),
                    mode: RuleMode::ReviewWithHold,
                },
            )
            .pre_trade_instance(
                ReviewRulePolicy::new(instrument_rules),
                PolicyInstance {
                    name: Some("restricted-instruments".to_owned()),
                    mode: RuleMode::Reject,
                },
            )
            .build()?;
        engine.accounts().register_group(&[new_client], group)?;

        let quantity = Quantity::from_str("10")?;
        let price = Price::from_str("25")?;
        let run = |account_id, instrument| {
            engine.execute_pre_trade_dry_run(WithOrderReview {
                inner: OrderOperation {
                    account_id,
                    instrument,
                    side: Side::Buy,
                    trade_amount: TradeAmount::Quantity(quantity),
                    price: Some(price),
                },
                review: OrderReview {
                    confirmed: false,
                    already_held: false,
                },
            })
        };
        let review = run(new_client, aapl.clone());
        assert!(review.is_pass());
        assert_eq!(review.reviews().len(), 1);
        assert_eq!(review.reviews()[0].mode, RuleMode::ReviewWithHold);

        let check_rejected = |account, instrument| {
            let result = run(account, instrument);
            let rejects = result.rejects().expect("order must be rejected");
            assert_eq!(rejects.len(), 1);
            assert_eq!(rejects[0].code, RejectCode::ComplianceRestriction);
            assert!(result.reviews().is_empty());
        };
        check_rejected(restricted, msft.clone());
        let pass = run(restricted, aapl);
        assert!(pass.is_pass());
        assert!(pass.reviews().is_empty());

        engine
            .configure()
            .review_rule("restricted-instruments", |settings| {
                settings.set_global(Some(ReviewRuleInstruments::Exact(vec![tsla.clone()])))
            })?;
        check_rejected(AccountId::from_u64(1003), tsla);
        check_rejected(restricted, msft);
        Ok(())
    }

    main()
}

fn aapl_usd_order(quantity: &str, price: &str) -> OrderOperation {
    OrderOperation {
        instrument: Instrument::new(
            Asset::new("AAPL").expect("AAPL must be valid"),
            Asset::new("USD").expect("USD must be valid"),
        ),
        account_id: AccountId::from_u64(99224416),
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(
            Quantity::from_str(quantity).expect("quantity must be valid"),
        ),
        price: Some(Price::from_str(price).expect("price must be valid")),
    }
}

struct HistoricalOrderMetadata;

fn historical_order_metadata(_order: &OrderOperation) -> HistoricalOrderMetadata {
    HistoricalOrderMetadata
}

#[allow(dead_code)]
fn aapl_usd_report(pnl: &str, fee: &str) -> PitExecutionReport {
    PitExecutionReport {
        inner: WithFinancialImpact {
            inner: (),
            financial_impact: FinancialImpact {
                pnl: Pnl::from_str(pnl).expect("pnl must be valid"),
                fee: Fee::from_str(fee).expect("fee must be valid"),
            },
        },
        operation: ExecutionReportOperation {
            instrument: Instrument::new(
                Asset::new("AAPL").expect("AAPL must be valid"),
                Asset::new("USD").expect("USD must be valid"),
            ),
            account_id: AccountId::from_u64(99224416),
            side: Side::Buy,
        },
    }
}

// --- Policy-API: Block an Account from an Adjustment Callback ---

struct BlockOnAdjustmentPolicy;

impl<Order, ExecutionReport, AccountAdjustment, Sync>
    PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync> for BlockOnAdjustmentPolicy
where
    Sync: openpit::SyncMode,
{
    fn name(&self) -> &str {
        "BlockOnAdjustmentPolicy"
    }

    fn apply_account_adjustment(
        &self,
        _ctx: &AccountAdjustmentContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
        _account_id: AccountId,
        _adjustment: &AccountAdjustment,
        _mutations: &mut Mutations,
    ) -> Result<PolicyAccountAdjustmentResult, Rejects> {
        Ok(PolicyAccountAdjustmentResult {
            account_adjustments: Vec::new(),
            account_blocks: vec![AccountBlock::new(
                "BlockOnAdjustmentPolicy",
                RejectCode::AccountBlocked,
                "blocked by account-adjustment policy",
                "custom policy reported an account block from a callback",
            )],
        })
    }
}

// --- Tests ---

#[test]
fn example_wiki_domain_types_create_validated_values() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Domain-Types/
    // - Create Validated Values
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{Asset, Pnl, Price, Quantity};

    // Build validated value objects at the integration boundary.
    let asset = Asset::new("AAPL").expect("asset code must be valid");
    let quantity = Quantity::from_str("10.5").expect("quantity must be valid");
    let price = Price::from_str("185").expect("price must be valid");
    let pnl = Pnl::from_str("-12.5").expect("pnl must be valid");

    // The wrappers normalize formatting while preserving domain meaning.
    assert_eq!(asset.as_ref(), "AAPL");
    assert_eq!(quantity.to_string(), "10.5");
    assert_eq!(price.to_string(), "185");
    assert_eq!(pnl.to_string(), "-12.5");
    Ok(())
}

#[test]
fn example_wiki_domain_types_directional_types() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Domain-Types/
    // - Work With Directional Types
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{PositionSide, Side};

    // Directional helpers keep side logic explicit instead of comparing raw
    // strings.
    assert_eq!(Side::Buy.opposite(), Side::Sell);
    assert_eq!(Side::Sell.sign(), -1);
    assert_eq!(PositionSide::Long.opposite(), PositionSide::Short);
    Ok(())
}

#[test]
fn example_wiki_domain_types_leverage() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Domain-Types/ - Create Leverage
    // Keep this example in sync with the matching wiki example.
    use openpit::param::Leverage;

    // Pick the constructor that matches the upstream representation you
    // receive.
    let from_multiplier = Leverage::from_u16(100).expect("valid leverage");
    let from_float = Leverage::from_f64(100.5).expect("valid leverage");

    // Both constructors end up with the same strongly typed leverage wrapper.
    assert_eq!(from_multiplier.value(), 100.0);
    assert_eq!(from_float.value(), 100.5);
    Ok(())
}

#[test]
fn example_wiki_getting_started_build_engine() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Getting-Started/ - Build an Engine
    // Keep this example in sync with the matching wiki example.
    use std::time::Duration;

    use openpit::param::{AccountId, Asset, Fee, Pnl, Price, Quantity, Side, TradeAmount, Volume};
    use openpit::pretrade::policies::{
        OrderSizeAssetBarrier, OrderSizeBrokerBarrier, OrderSizeLimit, OrderSizeLimitPolicy,
        OrderSizeLimitSettings, OrderValidationPolicy, PnlBoundsBrokerBarrier,
        PnlBoundsKillSwitchPolicy, PnlBoundsKillSwitchSettings, RateLimit, RateLimitBrokerBarrier,
        RateLimitPolicy, RateLimitSettings,
    };
    use openpit::storage::NoLocking;
    use openpit::{Engine, Instrument};
    use openpit::{
        ExecutionReportOperation, FinancialImpact, OrderOperation, WithExecutionReportOperation,
        WithFinancialImpact,
    };

    fn main() -> Result<(), Box<dyn std::error::Error>> {
        let aapl = Asset::new("AAPL")?;
        let usd = Asset::new("USD")?;

        // 1. Build the engine builder.
        type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;
        let builder = Engine::builder::<OrderOperation, Report, ()>().no_sync();

        // 2. Configure policies.
        let pnl_policy = PnlBoundsKillSwitchPolicy::new(
            PnlBoundsKillSwitchSettings::new(
                [PnlBoundsBrokerBarrier {
                    mode: openpit::pretrade::RuleMode::Reject,
                    settlement_asset: usd.clone(),
                    lower_bound: Some(Pnl::from_str("-1000")?),
                    upper_bound: None,
                }],
                [],
            )?,
            builder.storage_builder(),
        );

        let rate_limit_policy = RateLimitPolicy::new(
            RateLimitSettings::new(
                [RateLimitBrokerBarrier {
                    mode: openpit::pretrade::RuleMode::Reject,
                    limit: RateLimit {
                        max_orders: 100,
                        window: Duration::from_secs(1),
                    },
                }],
                [],
                [],
                [],
            )?,
            builder.storage_builder(),
        );

        // 3. Build the engine (one time at the platform initialization).
        let engine = builder
            .pre_trade(OrderValidationPolicy::new())
            .pre_trade(pnl_policy)
            .pre_trade(rate_limit_policy)
            // Quantity is keyed by the underlying asset, notional by the
            // settlement asset; broker caps apply on top.
            .pre_trade(OrderSizeLimitPolicy::<NoLocking>::new(
                OrderSizeLimitSettings::new(
                    Some(OrderSizeBrokerBarrier {
                        limit: OrderSizeLimit {
                            max_quantity: Some(Quantity::from_str("500")?),
                            max_notional: Some(Volume::from_str("100000")?),
                        },
                    }),
                    [
                        OrderSizeAssetBarrier {
                            limit: OrderSizeLimit {
                                max_quantity: Some(Quantity::from_str("200")?),
                                max_notional: None,
                            },
                            asset: aapl.clone(),
                        },
                        OrderSizeAssetBarrier {
                            limit: OrderSizeLimit {
                                max_quantity: None,
                                max_notional: Some(Volume::from_str("50000")?),
                            },
                            asset: usd.clone(),
                        },
                    ],
                    [],
                )?,
            ))
            .build()?;

        // 4. Check an order.
        let order = OrderOperation {
            instrument: Instrument::new(aapl.clone(), usd.clone()),
            account_id: AccountId::from_u64(99224416),
            side: Side::Buy,
            trade_amount: TradeAmount::Quantity(Quantity::from_str("100")?),
            price: Some(Price::from_str("185")?),
        };

        let request = engine.start_pre_trade(order).map_err(|rejects| {
            let message = rejects
                .iter()
                .map(|r| {
                    format!(
                        "rejected by {} [{}]: {} ({})",
                        r.policy, r.code, r.reason, r.details,
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            std::io::Error::other(message)
        })?;

        // 5. Quick, lightweight checks, such as fat-finger scope or enabled
        //    killswitch, were performed during pre-trade request creation. The
        //    system state has not yet changed, except in cases where each
        //    request, even rejected ones, must be considered (for example,
        //    to prevent frequent transfers). Before the heavy-duty checks,
        //    other work on the request can be performed simply by holding
        //    the request object.

        // 6. Real pre-trade and risk control.
        let mut reservation = request.execute().map_err(|rejects| {
            let message = rejects
                .iter()
                .map(|r| {
                    format!(
                        "rejected by {} [{}]: {} ({})",
                        r.policy, r.code, r.reason, r.details,
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            std::io::Error::other(message)
        })?;

        // Optional shortcut for the same two-stage flow:
        // let reservation = engine.execute_pre_trade(order)?;

        if !reservation.reviews().is_empty() {
            // Leave unsent. On approval, rerun with the order-review reader
            // enabled and `confirmed` set.
            // Add `already_held` only if Spot Funds kept its own hold in the
            // committed review.
            reservation.commit();
            return Ok(());
        }

        // 7. If the request is successfully sent to the venue, it must be
        //    committed. The rollback must be called otherwise to revert all
        //    performed reservations.
        reservation.commit();

        // 8. The order goes to the venue and returns with an execution report.
        let report = WithExecutionReportOperation {
            inner: WithFinancialImpact {
                inner: (),
                financial_impact: FinancialImpact {
                    pnl: Pnl::from_str("-50")?,
                    fee: Fee::from_str("3.4")?,
                },
            },
            operation: ExecutionReportOperation {
                instrument: Instrument::new(aapl, usd),
                account_id: AccountId::from_u64(99224416),
                side: Side::Buy,
            },
        };

        let result = engine.apply_execution_report(&report);
        for outcome in &result.account_pnls {
            eprintln!("account P&L outcome for {}", outcome.account_id);
        }
        for outcome in &result.account_adjustments {
            eprintln!(
                "account adjustment from group {}",
                outcome.policy_group_id.value()
            );
        }

        // 9. After each execution report is applied, the system may report
        //    that it has been determined in advance that all subsequent
        //    requests will be rejected if the account status does not change.
        assert!(result.account_blocks.is_empty());
        Ok(())
    }

    main()
}

#[test]
fn example_wiki_pipeline_start_stage_reject() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    // - Handle a Start-Stage Reservation
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");

    // Start stage returns either a reject or a deferred request handle.
    match engine.start_pre_trade(order) {
        Ok(request) => {
            // Keep the request object if later code wants to enter the main
            // stage.
            let _request = request;
        }
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "rejected by {} [{}]: {} ({})",
                    reject.policy, reject.code, reject.reason, reject.details
                );
            }
        }
    }
    Ok(())
}

#[test]
fn example_wiki_pipeline_main_stage_finalize() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    // - Execute the Main Stage and Finalize the Reservation
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");

    let request = engine
        .start_pre_trade(order)
        .expect("start stage must pass");

    // Main stage consumes the deferred request and returns reservation or
    // rejects.
    match request.execute() {
        Ok(mut reservation) => {
            // Commit only after the caller knows the reservation should become
            // durable.
            reservation.commit()
        }
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "rejected by {} [{}]: {} ({})",
                    reject.policy, reject.code, reject.reason, reject.details
                );
            }
        }
    }
    Ok(())
}

#[test]
fn example_wiki_getting_started_run_order() {
    // Source: https://wiki.openpit.dev/Getting-Started/
    // - Run an Order Through the Engine
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()
        .expect("engine must build");
    let order = aapl_usd_order("100", "185");

    let request = match engine.start_pre_trade(order) {
        Ok(request) => request,
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "rejected by {} [{}]: {} ({})",
                    reject.policy, reject.code, reject.reason, reject.details
                );
            }
            return;
        }
    };

    let mut reservation = match request.execute() {
        Ok(reservation) => reservation,
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "rejected by {} [{}]: {} ({})",
                    reject.policy, reject.code, reject.reason, reject.details
                );
            }
            return;
        }
    };

    reservation.commit();
}

#[test]
fn example_wiki_pipeline_shortcut_start_and_main() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    // - Shortcut for Start + Main Stages
    // Source: https://wiki.openpit.dev/Getting-Started/
    // - Shortcut for Start + Main Stages
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");

    // The shortcut runs start stage and main stage as one convenience call.
    match engine.execute_pre_trade(order) {
        Ok(mut reservation) => {
            // Finalization is still explicit even when the two stages are
            // composed.
            reservation.commit()
        }
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "rejected by {} [{}]: {} ({})",
                    reject.policy, reject.code, reject.reason, reject.details
                );
            }
        }
    }
    Ok(())
}

#[test]
fn example_wiki_pipeline_apply_drop_copy() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    // - Apply a Historical Order with Drop Copy
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");
    let mut applied = false;
    let mut persist_historical_order_metadata = |_: &HistoricalOrderMetadata| {
        applied = true;
        Ok::<(), std::io::Error>(())
    };

    let metadata = historical_order_metadata(&order);
    match engine.apply_drop_copy(order) {
        Ok(mut operation) => {
            eprintln!(
                "applied; account blocked: {}",
                operation.is_account_blocked()
            );
            // Store the historical order, then make the bookkeeping durable.
            match persist_historical_order_metadata(&metadata) {
                Ok(()) => operation.commit(),
                Err(persistence_error) => {
                    operation.rollback();
                    return Err(persistence_error.into());
                }
            }
        }
        Err(rejects) => {
            for reject in rejects.iter() {
                eprintln!(
                    "could not apply historical order: {} [{}]: {}",
                    reject.policy, reject.code, reject.reason
                );
            }
        }
    }

    assert!(applied, "apply_drop_copy rejected the wiki example");

    Ok(())
}

#[test]
fn example_wiki_pipeline_apply_post_trade_feedback() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-trade-Pipeline/
    // - Apply Post-Trade Feedback
    // Source: https://wiki.openpit.dev/Getting-Started/
    // - Apply Post-Trade Feedback
    // Keep this example in sync with the matching wiki example.
    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let report = aapl_usd_report("-50", "3.4");

    // Execution reports feed realized outcomes back into cumulative policy
    // state.
    let result = engine.apply_execution_report(&report);
    for outcome in &result.account_pnls {
        eprintln!("account P&L outcome for {}", outcome.account_id);
    }
    for outcome in &result.account_adjustments {
        eprintln!(
            "account adjustment from group {}",
            outcome.policy_group_id.value()
        );
    }
    if !result.account_blocks.is_empty() {
        eprintln!("halt new orders until the blocked state is cleared");
    }
    assert!(result.account_blocks.is_empty());

    Ok(())
}

#[test]
fn example_wiki_account_adjustments() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Account-Adjustments/
    // - Examples → Rust
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountId, AdjustmentAmount, Asset, PositionMode, PositionSize, Price};
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation,
        AccountAdjustmentPositionOperation, Engine, Instrument,
    };

    #[derive(Clone)]
    enum AccountAdjustmentOperation {
        Balance(AccountAdjustmentBalanceOperation),
        Position(AccountAdjustmentPositionOperation),
    }

    #[derive(Clone)]
    struct AccountAdjustment {
        operation: AccountAdjustmentOperation,
        amount: AccountAdjustmentAmount,
    }

    // Build one batch that mixes balance and position adjustments.
    let account_id = AccountId::from_u64(99224416);

    let adjustments = vec![
        AccountAdjustment {
            operation: AccountAdjustmentOperation::Balance(AccountAdjustmentBalanceOperation {
                asset: Asset::new("USD")?,
                average_entry_price: None,
            }),
            amount: AccountAdjustmentAmount {
                balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("10000")?)),
                held: None,
                incoming: None,
            },
        },
        AccountAdjustment {
            operation: AccountAdjustmentOperation::Position(AccountAdjustmentPositionOperation {
                instrument: Instrument::new(Asset::new("SPX")?, Asset::new("USD")?),
                collateral_asset: Asset::new("USD")?,
                average_entry_price: Price::from_str("95000")?,
                mode: PositionMode::Hedged,
                leverage: None,
            }),
            amount: AccountAdjustmentAmount {
                balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("-3")?)),
                held: None,
                incoming: None,
            },
        },
    ];

    struct AcceptAllAdjustments;

    impl<Sync> openpit::pretrade::PreTradePolicy<(), (), AccountAdjustment, Sync>
        for AcceptAllAdjustments
    where
        Sync: openpit::SyncMode,
    {
        fn name(&self) -> &'static str {
            "AcceptAllAdjustments"
        }

        fn apply_account_adjustment(
            &self,
            _ctx: &openpit::AccountAdjustmentContext<
                <Sync as openpit::SyncMode>::StorageLockingPolicyFactory,
            >,
            _account_id: openpit::param::AccountId,
            _adjustment: &AccountAdjustment,
            _mutations: &mut openpit::Mutations,
        ) -> Result<openpit::pretrade::PolicyAccountAdjustmentResult, openpit::pretrade::Rejects>
        {
            Ok(openpit::pretrade::PolicyAccountAdjustmentResult {
                account_adjustments: Vec::new(),
                account_blocks: Vec::new(),
            })
        }
    }

    // The engine validates the whole batch atomically.
    let engine = Engine::builder::<(), (), AccountAdjustment>()
        .no_sync()
        .pre_trade(AcceptAllAdjustments)
        .build()?;
    let result = engine.apply_account_adjustment(account_id, &adjustments)?;
    assert!(result.account_blocks.is_empty());

    for adjustment in &adjustments {
        assert!(adjustment.amount.balance.is_some());
        match &adjustment.operation {
            AccountAdjustmentOperation::Balance(balance) => {
                assert_eq!(balance.asset, Asset::new("USD")?);
            }
            AccountAdjustmentOperation::Position(position) => {
                assert_eq!(position.mode, PositionMode::Hedged);
            }
        }
    }
    Ok(())
}

#[test]
fn example_wiki_account_adjustments_balance_limit_policy() -> Result<(), Box<dyn std::error::Error>>
{
    // Source: https://wiki.openpit.dev/Account-Adjustments/
    // - Balance Limit Policy → Rust
    // Keep this example in sync with the matching wiki example.
    use std::sync::Arc;

    use openpit::param::{AccountId, Volume};
    use openpit::pretrade::PreTradePolicy;
    use openpit::pretrade::{Reject, RejectCode, RejectScope, Rejects};
    use openpit::storage::{CreateStorageFor, LockingPolicyFactory, Storage, StorageBuilder};
    use openpit::{AccountAdjustmentContext, Mutation, Mutations};

    struct BalanceLimitPolicy<StorageLockingPolicyFactory>
    where
        StorageLockingPolicyFactory: LockingPolicyFactory,
    {
        max_total: Volume,
        totals: Arc<Storage<String, Volume, StorageLockingPolicyFactory::Policy>>,
    }

    impl<StorageLockingPolicyFactory> BalanceLimitPolicy<StorageLockingPolicyFactory>
    where
        StorageLockingPolicyFactory: LockingPolicyFactory + CreateStorageFor<String>,
    {
        fn new(
            max_total: Volume,
            storage_builder: &StorageBuilder<StorageLockingPolicyFactory>,
        ) -> Self {
            Self {
                max_total,
                totals: Arc::new(storage_builder.create_for_bound_key()),
            }
        }
    }

    /// Adjustment type must expose an asset and a delta amount.
    trait HasAssetDelta {
        fn asset_id(&self) -> &str;
        fn delta(&self) -> Volume;
    }

    impl<Order, ExecutionReport, AccountAdjustment, Sync, StorageLockingPolicyFactory>
        PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync>
        for BalanceLimitPolicy<StorageLockingPolicyFactory>
    where
        AccountAdjustment: HasAssetDelta,
        Sync: openpit::SyncMode,
        StorageLockingPolicyFactory: LockingPolicyFactory + CreateStorageFor<String>,
        StorageLockingPolicyFactory::Policy: 'static,
    {
        fn name(&self) -> &str {
            "BalanceLimitPolicy"
        }

        fn apply_account_adjustment(
            &self,
            _ctx: &AccountAdjustmentContext<
                <Sync as openpit::SyncMode>::StorageLockingPolicyFactory,
            >,
            _account_id: AccountId,
            adjustment: &AccountAdjustment,
            mutations: &mut Mutations,
        ) -> Result<openpit::pretrade::PolicyAccountAdjustmentResult, Rejects> {
            let asset_id = adjustment.asset_id().to_owned();
            let delta = adjustment.delta();

            let prev_total = self
                .totals
                .with(&asset_id, |total| *total)
                .unwrap_or(Volume::ZERO);

            let new_total = prev_total.checked_add(delta).map_err(|error| {
                Rejects::from(Reject::new(
                    "BalanceLimitPolicy",
                    RejectScope::Account,
                    RejectCode::RiskLimitExceeded,
                    "invalid adjustment total",
                    error.to_string(),
                ))
            })?;

            if new_total > self.max_total {
                return Err(Rejects::from(Reject::new(
                    "BalanceLimitPolicy",
                    RejectScope::Account,
                    RejectCode::RiskLimitExceeded,
                    "cumulative adjustment exceeds limit",
                    format!("asset {asset_id}: {new_total} > {}", self.max_total),
                )));
            }

            // Apply immediately so later adjustments in the same batch see the
            // updated total.
            self.totals.with_mut(
                asset_id.clone(),
                || Volume::ZERO,
                |entry, _is_new| {
                    *entry = new_total;
                },
            );

            // Register rollback: restore previous absolute value.
            // Safe because account adjustment batches are fully internal.
            let rollback_totals = Arc::clone(&self.totals);
            let rollback_asset = asset_id;

            mutations.push(Mutation::new(
                || {
                    // Commit is empty: state was applied eagerly.
                },
                move || {
                    // Rollback: restore absolute value captured before
                    // modification.
                    rollback_totals.with_mut(
                        rollback_asset,
                        || Volume::ZERO,
                        |entry, _is_new| {
                            *entry = prev_total;
                        },
                    );
                },
            ));

            Ok(openpit::pretrade::PolicyAccountAdjustmentResult {
                account_adjustments: Vec::new(),
                account_blocks: Vec::new(),
            })
        }
    }

    struct SimpleAdjustment {
        asset: String,
        delta: Volume,
    }

    impl HasAssetDelta for SimpleAdjustment {
        fn asset_id(&self) -> &str {
            &self.asset
        }
        fn delta(&self) -> Volume {
            self.delta
        }
    }

    let builder = Engine::builder::<(), (), SimpleAdjustment>().no_sync();
    let policy = BalanceLimitPolicy::new(Volume::from_str("1000000")?, builder.storage_builder());
    let engine = builder.pre_trade(policy).build()?;

    let result = engine.apply_account_adjustment(
        AccountId::from_u64(99224416),
        &[SimpleAdjustment {
            asset: "USD".to_string(),
            delta: Volume::from_str("100")?,
        }],
    )?;
    assert!(result.account_blocks.is_empty());
    Ok(())
}

#[test]
fn example_wiki_policy_rollback_safety() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policy-API/
    // - Rollback Safety Pattern → Rust
    // Keep this example in sync with the matching wiki example.
    use std::cell::RefCell;
    use std::rc::Rc;

    use openpit::param::Volume;
    use openpit::pretrade::{
        PolicyPreTradeResult, PostTradeContext, PreTradeContext, PreTradePolicy, Reject,
        RejectCode, RejectScope, Rejects,
    };
    use openpit::{Mutation, Mutations};

    struct ReserveThenValidatePolicy {
        reserved: Rc<RefCell<Volume>>,
        next: Volume,
        limit: Volume,
    }

    impl<Order, ExecutionReport, AccountAdjustment, Sync>
        PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync>
        for ReserveThenValidatePolicy
    where
        Sync: openpit::SyncMode,
    {
        fn name(&self) -> &str {
            "ReserveThenValidatePolicy"
        }

        fn perform_pre_trade_check(
            &self,
            _ctx: &PreTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _order: &Order,
            mutations: &mut Mutations,
        ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
            let prev = *self.reserved.borrow();
            let rollback_reserved = Rc::clone(&self.reserved);
            let next = self.next;
            *self.reserved.borrow_mut() = next;

            mutations.push(Mutation::new(
                || {
                    // Commit is empty: state was applied eagerly.
                },
                move || {
                    *rollback_reserved.borrow_mut() = prev;
                },
            ));

            if next > self.limit {
                return Err(Rejects::from(Reject::new(
                    <Self as PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync>>::name(
                        self,
                    ),
                    RejectScope::Order,
                    RejectCode::RiskLimitExceeded,
                    "temporary reservation exceeds limit",
                    format!("reserved {}, limit: {}", next, self.limit),
                )));
            }
            Ok(None)
        }

        fn apply_execution_report(
            &self,
            _ctx: &PostTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _report: &ExecutionReport,
        ) -> Option<openpit::PostTradeResult> {
            None
        }
    }

    let reserved = Rc::new(RefCell::new(Volume::from_str("0")?));

    let reserve_policy = ReserveThenValidatePolicy {
        reserved: Rc::clone(&reserved),
        next: Volume::from_str("100")?,
        limit: Volume::from_str("50")?,
    };

    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(reserve_policy)
        .build()?;

    let request = engine.start_pre_trade(aapl_usd_order("10", "25"))?;
    let rejects = match request.execute() {
        Ok(_) => panic!("main stage must reject"),
        Err(rejects) => rejects,
    };
    assert_eq!(rejects[0].code, RejectCode::RiskLimitExceeded);
    assert_eq!(reserved.borrow().to_string(), "0");
    Ok(())
}

#[test]
fn example_wiki_policy_notional_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policy-API/
    // - Custom Main-Stage Policy → Rust
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{TradeAmount, Volume};
    use openpit::pretrade::{
        PolicyPreTradeResult, PostTradeContext, PreTradeContext, PreTradePolicy, Reject,
        RejectCode, RejectScope, Rejects,
    };
    use openpit::Mutations;
    use openpit::{HasOrderPrice, HasTradeAmount};

    struct NotionalCapPolicy {
        // Policy-local config: reject any order above this absolute notional.
        max_abs_notional: Volume,
    }

    impl<Order, ExecutionReport, AccountAdjustment, Sync>
        PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync> for NotionalCapPolicy
    where
        Order: HasTradeAmount + HasOrderPrice,
        Sync: openpit::SyncMode,
    {
        fn name(&self) -> &str {
            "NotionalCapPolicy"
        }

        fn perform_pre_trade_check(
            &self,
            _ctx: &PreTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            order: &Order,
            _mutations: &mut Mutations,
        ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
            // Translate the public order surface into one number that
            // this policy can reason about: requested notional.
            let trade_amount =
                match order.trade_amount() {
                    Ok(trade_amount) => trade_amount,
                    Err(error) => {
                        return Err(Rejects::from(Reject::new(
                            <Self as PreTradePolicy<
                                Order,
                                ExecutionReport,
                                AccountAdjustment,
                                Sync,
                            >>::name(self),
                            RejectScope::Order,
                            RejectCode::MissingRequiredField,
                            "required order field missing",
                            error.to_string(),
                        )));
                    }
                };
            let price =
                match order.price() {
                    Ok(price) => price,
                    Err(error) => {
                        return Err(Rejects::from(Reject::new(
                            <Self as PreTradePolicy<
                                Order,
                                ExecutionReport,
                                AccountAdjustment,
                                Sync,
                            >>::name(self),
                            RejectScope::Order,
                            RejectCode::MissingRequiredField,
                            "required order field missing",
                            error.to_string(),
                        )));
                    }
                };
            let requested_notional =
                match (trade_amount, price) {
                    (TradeAmount::Volume(volume), _) => volume,
                    (TradeAmount::Quantity(quantity), Some(price)) => {
                        match price.calculate_volume(quantity) {
                            Ok(v) => v,
                            Err(_) => {
                                return Err(Rejects::from(Reject::new(
                                    <Self as PreTradePolicy<
                                        Order,
                                        ExecutionReport,
                                        AccountAdjustment,
                                        Sync,
                                    >>::name(self),
                                    RejectScope::Order,
                                    RejectCode::OrderValueCalculationFailed,
                                    "order value calculation failed",
                                    "price and quantity could not be used to evaluate notional",
                                )));
                            }
                        }
                    }
                    (TradeAmount::Quantity(_), None) => {
                        return Err(Rejects::from(Reject::new(
                            <Self as PreTradePolicy<
                                Order,
                                ExecutionReport,
                                AccountAdjustment,
                                Sync,
                            >>::name(self),
                            RejectScope::Order,
                            RejectCode::OrderValueCalculationFailed,
                            "order value calculation failed",
                            "price not provided for evaluating cash flow/notional/volume",
                        )));
                    }
                    _ => {
                        return Err(Rejects::from(Reject::new(
                            <Self as PreTradePolicy<
                                Order,
                                ExecutionReport,
                                AccountAdjustment,
                                Sync,
                            >>::name(self),
                            RejectScope::Order,
                            RejectCode::UnsupportedOrderType,
                            "unsupported order type",
                            "custom trade amount variant is not supported by this policy",
                        )));
                    }
                };

            if requested_notional > self.max_abs_notional {
                // Business validation failures should become explicit rejects.
                return Err(Rejects::from(Reject::new(
                    <Self as PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync>>::name(
                        self,
                    ),
                    RejectScope::Order,
                    RejectCode::RiskLimitExceeded,
                    "strategy cap exceeded",
                    format!(
                        "requested notional {}, max allowed: {}",
                        requested_notional, self.max_abs_notional
                    ),
                )));
            }
            Ok(None)
        }

        fn apply_execution_report(
            &self,
            _ctx: &PostTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _report: &ExecutionReport,
        ) -> Option<openpit::PostTradeResult> {
            None
        }
    }

    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(NotionalCapPolicy {
            max_abs_notional: Volume::from_str("1000")?,
        })
        .build()?;

    let request = engine.start_pre_trade(aapl_usd_order("10", "25"))?;
    request.execute()?.commit();

    let request = engine.start_pre_trade(aapl_usd_order("100", "25"))?;
    let rejects = match request.execute() {
        Ok(_) => panic!("main stage must reject"),
        Err(rejects) => rejects,
    };
    assert_eq!(rejects[0].code, RejectCode::RiskLimitExceeded);
    Ok(())
}

#[test]
fn example_wiki_policy_blocks_account_from_adjustment() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policy-API/
    // - Block an Account from an Adjustment Callback
    let engine = Engine::builder::<OrderOperation, (), ()>()
        .no_sync()
        .pre_trade(BlockOnAdjustmentPolicy)
        .build()?;
    let account = AccountId::from_u64(99224416);

    let adjustment_result = engine.apply_account_adjustment(account, &[()])?;
    assert_eq!(adjustment_result.account_blocks.len(), 1);
    let rejects = match engine.start_pre_trade(aapl_usd_order("10", "25")) {
        Ok(_) => panic!("blocked account must fail the start stage"),
        Err(rejects) => rejects,
    };
    assert_eq!(rejects[0].code, RejectCode::AccountBlocked);
    Ok(())
}

#[test]
fn example_wiki_policy_api_custom_rust_models() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policy-API/ - Rust Custom Models
    // Keep the model definitions in sync with the matching wiki example.
    use std::ops::Deref;

    use openpit::{ExecutionReportOperation, OrderOperation};

    struct StrategyOrder {
        inner: OrderOperation,
        strategy_tag: String,
    }

    impl Deref for StrategyOrder {
        type Target = OrderOperation;

        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    struct StrategyReport {
        inner: ExecutionReportOperation,
        venue_exec_id: String,
    }

    impl Deref for StrategyReport {
        type Target = ExecutionReportOperation;

        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    let order = StrategyOrder {
        inner: aapl_usd_order("10", "25"),
        strategy_tag: "alpha".to_owned(),
    };
    let report = StrategyReport {
        inner: ExecutionReportOperation {
            instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
            account_id: AccountId::from_u64(99224416),
            side: Side::Buy,
        },
        venue_exec_id: "venue-42".to_owned(),
    };

    assert_eq!(order.strategy_tag, "alpha");
    assert_eq!(order.account_id, AccountId::from_u64(99224416));
    assert_eq!(report.venue_exec_id, "venue-42");
    assert_eq!(report.side, Side::Buy);
    Ok(())
}

#[test]
fn example_wiki_policies_order_validation() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/ - OrderValidationPolicy
    // Keep this example in sync with the matching wiki example.
    use openpit::pretrade::policies::OrderValidationPolicy;
    use openpit::{Engine, OrderOperation};

    let engine = Engine::builder::<OrderOperation, (), ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;

    let order = aapl_usd_order("100", "185");
    engine.start_pre_trade(order)?.execute()?.commit();
    Ok(())
}

#[test]
fn example_wiki_policies_rate_limit() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy
    // Keep this example in sync with the matching wiki example.
    use std::time::Duration;

    use openpit::pretrade::policies::{
        RateLimit, RateLimitBrokerBarrier, RateLimitPolicy, RateLimitSettings,
    };
    use openpit::{Engine, OrderOperation, WithExecutionReportOperation, WithFinancialImpact};

    type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;
    let builder = Engine::builder::<OrderOperation, Report, ()>().no_sync();
    let policy = RateLimitPolicy::new(
        RateLimitSettings::new(
            [RateLimitBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                limit: RateLimit {
                    max_orders: 100,
                    window: Duration::from_secs(1),
                },
            }],
            [], // asset barriers
            [], // account barriers
            [], // account+asset barriers
        )?,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let order = aapl_usd_order("1", "100");
    engine.start_pre_trade(order)?.execute()?.commit();
    Ok(())
}

#[test]
fn example_wiki_rate_limit_review_modes() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/ - RateLimitPolicy review modes
    // Keep this example in sync with the matching wiki example.
    use std::time::Duration;

    use openpit::param::{AccountId, Asset, Price, Quantity, Side, TradeAmount};
    use openpit::pretrade::policies::{
        RateLimit, RateLimitBrokerBarrier, RateLimitPolicy, RateLimitSettings,
    };
    use openpit::pretrade::{RejectCode, RuleMode};
    use openpit::{Engine, Instrument, OrderOperation, OrderReview, WithOrderReview};

    let builder = Engine::builder::<WithOrderReview<OrderOperation>, (), ()>()
        .with_order_review()
        .no_sync();
    let policy = RateLimitPolicy::new(
        RateLimitSettings::new(
            [
                RateLimitBrokerBarrier {
                    mode: RuleMode::Reject,
                    limit: RateLimit {
                        max_orders: 3,
                        window: Duration::from_secs(3600),
                    },
                },
                RateLimitBrokerBarrier {
                    mode: RuleMode::ReviewWithoutHold,
                    limit: RateLimit {
                        max_orders: 1,
                        window: Duration::from_secs(3600),
                    },
                },
            ],
            [],
            [],
            [],
        )?,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;
    let mut order = WithOrderReview {
        inner: OrderOperation {
            instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
            account_id: AccountId::from_u64(99224416),
            side: Side::Buy,
            trade_amount: TradeAmount::Quantity(Quantity::from_str("1")?),
            price: Some(Price::from_str("100")?),
        },
        review: OrderReview::default(),
    };

    // The first order is accepted without review marks.
    let first = engine.start_pre_trade(order.clone())?;
    assert!(first.reviews().is_empty());
    first.execute()?.commit();

    // The second order is accepted with one review mark.
    let second = engine.start_pre_trade(order.clone())?;
    assert_eq!(second.reviews().len(), 1);
    assert_eq!(second.reviews()[0].code, RejectCode::RateLimitExceeded);
    assert_eq!(second.reviews()[0].mode, RuleMode::ReviewWithoutHold);
    second.execute()?.commit();

    // Confirm the second order: no mark, but the attempt still counts.
    order.review.confirmed = true;
    let confirmed = engine.start_pre_trade(order.clone())?;
    assert!(confirmed.reviews().is_empty());
    confirmed.execute()?.commit();

    // The third order is rejected after the confirmed attempt spent a unit.
    order.review.confirmed = false;
    let rejects = engine.start_pre_trade(order).unwrap_err();
    assert_eq!(rejects.len(), 1);
    assert_eq!(rejects[0].code, RejectCode::RateLimitExceeded);
    assert_eq!(rejects[0].mode, RuleMode::Reject);
    Ok(())
}

#[test]
fn example_wiki_policies_order_size_limit() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/ - OrderSizeLimitPolicy
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{Asset, Quantity, Volume};
    use openpit::pretrade::policies::{
        OrderSizeAssetBarrier, OrderSizeBrokerBarrier, OrderSizeLimit, OrderSizeLimitPolicy,
        OrderSizeLimitSettings,
    };
    use openpit::storage::NoLocking;
    use openpit::{Engine, OrderOperation, WithExecutionReportOperation, WithFinancialImpact};

    type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;
    let engine = Engine::builder::<OrderOperation, Report, ()>()
        .no_sync()
        // Quantity is keyed by the underlying asset, notional by the
        // settlement asset; broker caps apply on top.
        .pre_trade(OrderSizeLimitPolicy::<NoLocking>::new(
            OrderSizeLimitSettings::new(
                Some(OrderSizeBrokerBarrier {
                    limit: OrderSizeLimit {
                        max_quantity: Some(Quantity::from_str("500")?),
                        max_notional: Some(Volume::from_str("100000")?),
                    },
                }),
                [
                    OrderSizeAssetBarrier {
                        limit: OrderSizeLimit {
                            max_quantity: Some(Quantity::from_str("100")?),
                            max_notional: None,
                        },
                        asset: Asset::new("AAPL")?,
                    },
                    OrderSizeAssetBarrier {
                        limit: OrderSizeLimit {
                            max_quantity: None,
                            max_notional: Some(Volume::from_str("50000")?),
                        },
                        asset: Asset::new("USD")?,
                    },
                ],
                [],
            )?,
        ))
        .build()?;

    let order = aapl_usd_order("10", "100");
    engine.start_pre_trade(order)?.execute()?.commit();
    Ok(())
}

#[test]
fn example_wiki_policies_pnl_bounds_killswitch() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/
    // - PnlBoundsKillSwitchPolicy
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{Asset, Pnl};
    use openpit::pretrade::policies::{
        PnlBoundsBrokerBarrier, PnlBoundsKillSwitchPolicy, PnlBoundsKillSwitchSettings,
    };
    use openpit::{Engine, OrderOperation, WithExecutionReportOperation, WithFinancialImpact};

    type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;
    let builder = Engine::builder::<OrderOperation, Report, ()>().no_sync();
    let policy = PnlBoundsKillSwitchPolicy::new(
        PnlBoundsKillSwitchSettings::new(
            [PnlBoundsBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                settlement_asset: Asset::new("USD")?,
                lower_bound: Some(Pnl::from_str("-1000")?),
                upper_bound: Some(Pnl::from_str("500")?),
            }],
            [],
        )?,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let order = aapl_usd_order("1", "100");
    engine.start_pre_trade(order)?.execute()?.commit();
    Ok(())
}

#[test]
fn example_wiki_storage_custom_policy() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Storage/
    // - Custom Policy with Storage
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountId, Asset, Pnl};
    use openpit::storage::{LockingPolicyFactory, Storage, StorageBuilder};

    pub struct MyPolicy<StorageLockingPolicyFactory>
    where
        StorageLockingPolicyFactory: LockingPolicyFactory,
    {
        realized: Storage<(AccountId, Asset), Pnl, StorageLockingPolicyFactory::Policy>,
    }

    impl<StorageLockingPolicyFactory> MyPolicy<StorageLockingPolicyFactory>
    where
        StorageLockingPolicyFactory:
            LockingPolicyFactory + openpit::storage::CreateStorageFor<(AccountId, Asset)>,
    {
        pub fn new(storage_builder: &StorageBuilder<StorageLockingPolicyFactory>) -> Self {
            Self {
                realized: storage_builder.create_for_bound_key(),
            }
        }

        pub fn record_pnl(
            &self,
            account: AccountId,
            settlement: Asset,
            delta: Pnl,
        ) -> Result<(), openpit::param::Error> {
            self.realized.with_mut(
                (account, settlement),
                || Pnl::ZERO,
                |entry, _is_new| {
                    *entry = entry.checked_add(delta)?;
                    Ok(())
                },
            )
        }

        pub fn current_pnl(&self, account: AccountId, settlement: &Asset) -> Pnl {
            let key = (account, settlement.clone());
            self.realized
                .with(&key, |entry| *entry)
                .unwrap_or(Pnl::ZERO)
        }
    }

    let builder = Engine::builder::<(), (), ()>().no_sync();
    let policy = MyPolicy::new(builder.storage_builder());

    let account = AccountId::from_u64(1);
    let usd = Asset::new("USD")?;
    policy.record_pnl(account, usd.clone(), Pnl::from_str("-50")?)?;
    assert_eq!(policy.current_pnl(account, &usd), Pnl::from_str("-50")?);
    Ok(())
}

#[test]
fn example_wiki_storage_engine_builder() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Storage/
    // - Engine-Owned Builder Use
    // Keep this example in sync with the matching wiki example.
    use openpit::Engine;

    let builder = Engine::builder::<(), (), ()>().full_sync();
    let counters = builder
        .storage_builder()
        .create_for_bound_key::<&'static str, u64>();

    counters.with_mut(
        "ticks",
        || 0,
        |value, _is_new| {
            *value += 1;
        },
    );

    assert_eq!(counters.with(&"ticks", |value| *value), Some(1));
    assert!(counters.remove(&"ticks"));
    Ok(())
}

#[test]
fn example_wiki_policies_spot_funds() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Policies/ - SpotFundsPolicy
    // Keep this example in sync with the matching wiki example.
    use openpit::pretrade::policies::{SpotFundsPolicy, SpotFundsSettings};
    use openpit::{
        Engine, FullSync, OrderOperation, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    // Report and account-adjustment shapes composed from public SDK wrappers.
    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    // Limit-only mode: no market-data bundle.
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;
    drop(engine);
    Ok(())
}

#[test]
fn example_wiki_spot_funds_limit_only() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Spot-Funds/ - Limit-Only Mode
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{
        AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity, Side, TradeAmount,
    };
    use openpit::pretrade::policies::{SpotFundsPolicy, SpotFundsSettings};
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, FullSync, Instrument, OrderOperation, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    // Report and account-adjustment shapes composed from public SDK wrappers.
    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    // Limit-only mode: no market-data bundle.
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);

    // Seed 10000 USD of available funds through the account-adjustment
    // pipeline.
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: Asset::new("USD")?,
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("10000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;

    // Buy 10 AAPL @ 200 holds 2000 USD; available drops to 8000.
    let order = OrderOperation {
        instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
        account_id: account,
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(Quantity::from_str("10")?),
        price: Some(Price::from_str("200")?),
    };
    engine.execute_pre_trade(order)?.commit();
    Ok(())
}

#[test]
fn example_wiki_spot_funds_market_orders() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Spot-Funds/ - Market Orders
    // Keep this example in sync with the matching wiki example.
    use std::sync::Arc;

    use openpit::param::{
        AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity, Side, TradeAmount,
    };
    use openpit::pretrade::policies::{SpotFundsPolicy, SpotFundsSettings};
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, FullSync, Instrument, OrderOperation, Quote, QuoteTtl, SpotFundsMarketData,
        SpotFundsPricingSource, WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();

    // A shared market-data service feeds the policy's market-order pricing.
    let market_data = builder.market_data(QuoteTtl::Infinite).build();
    let aapl = Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?);
    let aapl_id = market_data.register(aapl.clone())?;
    market_data.push(
        aapl_id,
        Quote::new().with_mark(Price::from_str("200")?),
        std::time::Duration::ZERO,
    )?;

    // Worst-case slippage of 1500 bps, priced from the quote mark.
    let settings = SpotFundsSettings::new(1500, SpotFundsPricingSource::Mark, [])?;
    let bundle = SpotFundsMarketData::new(Arc::clone(&market_data));
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        settings,
        Some(bundle),
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: Asset::new("USD")?,
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("10000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;

    // Market buy (no price): priced at mark 200 + 15% = 230 per unit worst
    // case.
    let order = OrderOperation {
        instrument: aapl,
        account_id: account,
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(Quantity::from_str("5")?),
        price: None,
    };
    engine.execute_pre_trade(order)?.commit();
    Ok(())
}

#[test]
fn example_wiki_spot_funds_pnl_kill_switch_builder() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Spot-Funds/
    // - Self-Computed PnL Kill Switch / Configuring Barriers
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountId, Asset, Pnl};
    use openpit::pretrade::policies::{
        SpotFundsPnlBoundsAccountBarrier, SpotFundsPnlBoundsBarrier, SpotFundsPolicy,
    };
    use openpit::{
        Engine, FullSync, OrderOperation, SpotFundsMarketData, WithAccountAdjustmentAmount,
        WithAccountAdjustmentBalanceOperation, WithAccountAdjustmentBounds,
        WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let account = AccountId::from_u64(99224416);
    let usd = Asset::new("USD")?;

    // A global loss barrier of -1000, plus a tighter per-account barrier.
    let global_barrier = SpotFundsPnlBoundsBarrier {
        currency: usd.clone(),
        lower_bound: Some(Pnl::from_str("-1000")?),
        upper_bound: None,
        mode: openpit::pretrade::RuleMode::Reject,
    };
    let account_barrier = SpotFundsPnlBoundsAccountBarrier {
        barrier: SpotFundsPnlBoundsBarrier {
            currency: usd.clone(),
            lower_bound: Some(Pnl::from_str("-250")?),
            upper_bound: None,
            mode: openpit::pretrade::RuleMode::Reject,
        },
        account_id: account,
    };

    // The PnL kill switch is a distinct spot-funds builder entry point; it
    // produces the same SpotFundsPolicy, registered under the same name.
    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::pnl_bounds_kill_switch(
        [global_barrier],
        [],
        [account_barrier],
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    )?;
    let engine = builder.pre_trade(policy).build()?;

    // Harness only: silence the unused-engine warning; the wiki snippet stops
    // at the built engine.
    let _ = &engine;
    Ok(())
}

#[test]
fn example_wiki_spot_funds_pnl_kill_switch_reconfigure() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Spot-Funds/
    // - Self-Computed PnL Kill Switch / Runtime Reconfiguration
    // Keep this example in sync with the matching wiki example.
    use openpit::{
        Engine, OrderOperation, SpotFundsMarketData, WithAccountAdjustmentAmount,
        WithAccountAdjustmentBalanceOperation, WithAccountAdjustmentBounds,
        WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::pnl_bounds_kill_switch(
        [SpotFundsPnlBoundsBarrier {
            currency: Asset::new("USD")?,
            lower_bound: Some(Pnl::from_str("-1000")?),
            upper_bound: None,
            mode: openpit::pretrade::RuleMode::Reject,
        }],
        [],
        [],
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    )?;
    let engine = builder.pre_trade(policy).build()?;

    use openpit::param::{AccountId, Asset, Pnl};
    use openpit::pretrade::policies::{
        SpotFundsConfigError, SpotFundsPnlBoundsBarrier, SpotFundsPolicy,
    };
    use openpit::FullSync;

    let retuned_account = AccountId::from_u64(99224416);
    let forced_account = AccountId::from_u64(99224417);
    let usd = Asset::new("USD")?;
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;
    let new_lower = Pnl::from_str("-500")?;
    let outside = Pnl::from_str("-600")?;

    // Seed live PnL inside the current -1000 barrier.
    let seed = engine.configure().set_spot_funds_account_pnl(
        name,
        retuned_account,
        openpit::PnlState::Value(outside),
    )?;
    assert!(seed.account_blocks.is_empty());

    // Tightening the barrier checks the known account and records the block
    // now.
    let retune = engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_pnl_global_barriers([SpotFundsPnlBoundsBarrier {
                currency: usd.clone(),
                lower_bound: Some(new_lower),
                upper_bound: None,
                mode: openpit::pretrade::RuleMode::Reject,
            }])
        })?;
    assert_eq!(retune.account_blocks.len(), 1);
    assert_eq!(retune.account_blocks[0].account_id, retuned_account);

    // A force-set beyond the current barrier also returns its recorded block.
    let forced = engine.configure().set_spot_funds_account_pnl(
        name,
        forced_account,
        openpit::PnlState::Value(outside),
    )?;
    assert_eq!(forced.account_blocks.len(), 1);
    Ok(())
}

#[test]
fn example_wiki_spot_funds_pnl_axis_reconfigure() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Spot-Funds/
    // - Self-Computed PnL Kill Switch / Unrealized and Total PnL Bounds
    // Keep this example in sync with the matching wiki example. The engine,
    // market data and account purchase below are harness scaffolding.
    use std::sync::Arc;

    use openpit::param::{AccountId, AdjustmentAmount, Asset, PositionSize, Trade};
    use openpit::pretrade::policies::SpotFundsSettings;
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        ExecutionReportFillDetails, QuoteTtl, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let market_data = builder.market_data(QuoteTtl::Infinite).build();
    let usd = Asset::new("USD")?;
    let instrument = Instrument::new(Asset::new("AAPL")?, usd.clone());
    let aapl_id = market_data.register(instrument.clone())?;
    let initial_mark = Price::from_str("100")?;
    market_data.push(
        aapl_id,
        Quote::new().with_mark(initial_mark),
        std::time::Duration::ZERO,
    )?;
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        Some(SpotFundsMarketData::new(Arc::clone(&market_data))),
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;
    let account = AccountId::from_u64(99224416);
    engine.accounts().set_currency(account, usd.clone());
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: usd.clone(),
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("1000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;
    let mut reservation = engine.execute_pre_trade(aapl_usd_order("1", "100"))?;
    let lock = reservation.lock().clone();
    reservation.commit();
    let report = WithExecutionReportOperation {
        inner: WithExecutionReportFillDetails {
            inner: (),
            fill: ExecutionReportFillDetails {
                last_trade: Some(Trade {
                    price: initial_mark,
                    quantity: Quantity::from_str("1")?,
                }),
                fee: None,
                reserved_amount_before: TradeAmount::Quantity(Quantity::from_str("1")?),
                lock,
                is_final: true,
            },
        },
        operation: ExecutionReportOperation {
            instrument,
            account_id: account,
            side: Side::Buy,
        },
    };
    let bought = engine.apply_execution_report(&report);
    assert!(bought.account_blocks.is_empty());

    use openpit::param::{Pnl, Price};
    use openpit::pretrade::policies::{
        SpotFundsConfigError, SpotFundsPnlBoundsAxis, SpotFundsPnlBoundsBarrier, SpotFundsPolicy,
    };
    use openpit::pretrade::RejectCode;
    use openpit::{FullSync, Quote};

    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;
    market_data.push(
        aapl_id,
        Quote::new().with_mark(Price::from_str("90")?),
        std::time::Duration::ZERO,
    )?;
    let lower = Pnl::from_str("-5")?;
    let retune = engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_pnl_axis_global_barriers(
                SpotFundsPnlBoundsAxis::AccountUnrealized,
                [SpotFundsPnlBoundsBarrier {
                    currency: usd.clone(),
                    lower_bound: Some(lower),
                    upper_bound: None,
                    mode: openpit::pretrade::RuleMode::Reject,
                }],
            )
        })?;
    assert_eq!(retune.account_blocks.len(), 1);
    let outcome = &retune.account_blocks[0];
    assert_eq!(outcome.account_id, account);
    assert_eq!(outcome.block.code, RejectCode::PnlKillSwitchTriggered);
    assert_eq!(outcome.block.reason, "pnl kill switch triggered");
    Ok(())
}

#[test]
fn example_wiki_balance_reconciliation_delta_absolute() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Balance-Reconciliation/
    // - Delta Versus Absolute
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountId, AdjustmentAmount, Asset, PositionSize};
    use openpit::pretrade::policies::{SpotFundsPolicy, SpotFundsSettings};
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, FullSync, OrderOperation, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    // Report and account-adjustment shapes composed from public SDK wrappers.
    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);

    let seed = |amount: &str| -> Result<SpotAdjustment, Box<dyn std::error::Error>> {
        Ok(WithAccountAdjustmentAmount {
            inner: WithAccountAdjustmentBounds {
                inner: WithAccountAdjustmentBalanceOperation {
                    inner: AccountAdjustmentAmount::default(),
                    operation: AccountAdjustmentBalanceOperation {
                        asset: Asset::new("USD")?,
                        average_entry_price: None,
                    },
                },
                bounds: AccountAdjustmentBounds::default(),
            },
            amount: AccountAdjustmentAmount {
                balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str(amount)?)),
                held: None,
                incoming: None,
            },
        })
    };

    // First seed: available USD goes from 0 to 10000.
    let first = engine.apply_account_adjustment(account, &[seed("10000")?])?;
    let usd = first.outcomes[0].entry.balance.expect("balance changed");
    assert_eq!(usd.delta, PositionSize::from_str("10000")?);
    assert_eq!(usd.absolute, PositionSize::from_str("10000")?);

    // Second seed: available USD goes from 10000 to 15000.
    let second = engine.apply_account_adjustment(account, &[seed("15000")?])?;
    let usd = second.outcomes[0].entry.balance.expect("balance changed");
    // delta is the change to add to your own ledger; absolute is just a
    // snapshot.
    assert_eq!(usd.delta, PositionSize::from_str("5000")?);
    assert_eq!(usd.absolute, PositionSize::from_str("15000")?);
    Ok(())
}

#[test]
fn example_wiki_pre_trade_lock_persistence() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Pre-Trade-Lock/
    // - Persisting and Restoring a Lock
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{
        AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity, Side, Trade, TradeAmount,
    };
    use openpit::pretrade::policies::{SpotFundsPolicy, SpotFundsSettings};
    use openpit::pretrade::PreTradeLock;
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, ExecutionReportFillDetails, ExecutionReportOperation, FullSync, Instrument,
        OrderOperation, PolicyGroupId, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);
    let instrument = Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?);

    // Seed 10000 USD so the buy can be reserved.
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: Asset::new("USD")?,
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("10000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;

    // Buy 10 AAPL @ 200 holds 2000 USD and records the lock price (200).
    let order = OrderOperation {
        instrument: instrument.clone(),
        account_id: account,
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(Quantity::from_str("10")?),
        price: Some(Price::from_str("200")?),
    };
    let mut reservation = engine.execute_pre_trade(order)?;

    // Persist the lock in whatever format your store prefers. Here we walk the
    // entries and keep `(group, price-as-string)` pairs; the built-in serde
    // (`serde_json::to_string(reservation.lock())`) is an alternative.
    let persisted: Vec<(u16, String)> = reservation
        .lock()
        .entries()
        .map(|(group, price)| (group.value(), price.to_string()))
        .collect();

    reservation.commit();

    // --- After a process restart, rebuild the lock from your store. ---
    let restored = persisted
        .iter()
        .map(|(group, price)| {
            Ok::<_, Box<dyn std::error::Error>>((
                PolicyGroupId::new(*group),
                Price::from_str(price)?,
            ))
        })
        .collect::<Result<PreTradeLock, _>>()?;

    // The final fill must carry the restored lock so the policy reconciles the
    // 2000 USD it held against the real fill instead of blocking the account.
    let report = WithExecutionReportOperation {
        inner: WithExecutionReportFillDetails {
            inner: (),
            fill: ExecutionReportFillDetails {
                last_trade: Some(Trade {
                    price: Price::from_str("200")?,
                    quantity: Quantity::from_str("10")?,
                }),
                fee: None,
                reserved_amount_before: TradeAmount::Quantity(Quantity::from_str("10")?),
                lock: restored,
                is_final: true,
            },
        },
        operation: ExecutionReportOperation {
            instrument,
            account_id: account,
            side: Side::Buy,
        },
    };
    let result = engine.apply_execution_report(&report);
    assert!(result.account_blocks.is_empty());
    Ok(())
}

#[test]
fn example_wiki_account_groups_register_and_read() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Account-Groups/ - Examples → Rust
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountGroupId, AccountId};
    use openpit::pretrade::policies::OrderValidationPolicy;
    use openpit::{Engine, OrderOperation};

    let engine: openpit::LocalEngine<OrderOperation> = Engine::builder()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;

    // Group two accounts under one compact identifier.
    let accounts = engine.accounts();
    let hedge_book = AccountGroupId::from_u32(7)?;
    accounts.register_group(
        &[AccountId::from_u64(10), AccountId::from_u64(11)],
        hedge_book,
    )?;

    // Membership is readable by id, without enumerating the accounts.
    assert_eq!(accounts.group_of(AccountId::from_u64(10)), Some(hedge_book));
    assert_eq!(accounts.group_of(AccountId::from_u64(99)), None);

    // Removing the group is atomic too: every listed account must be a member.
    accounts.unregister_group(
        &[AccountId::from_u64(10), AccountId::from_u64(11)],
        hedge_book,
    )?;
    assert_eq!(accounts.group_of(AccountId::from_u64(10)), None);
    Ok(())
}

#[test]
fn example_wiki_account_block_unblock() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Account-Blocking/
    // - Examples → Rust
    // Keep this example in sync with the matching wiki example.
    use openpit::param::{AccountGroupId, AccountId};
    use openpit::pretrade::policies::OrderValidationPolicy;
    use openpit::{Engine, OrderOperation};

    let engine: openpit::LocalEngine<OrderOperation> = Engine::builder()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;

    let accounts = engine.accounts();

    // Block account 99224416 - all subsequent pre-trade orders are rejected.
    accounts.block(AccountId::from_u64(99224416), "compliance hold".to_string());

    // Unblock account 99224416 - pre-trade orders are allowed again.
    accounts.unblock(AccountId::from_u64(99224416));

    // Block every current and future member of a group in one call.
    let desk = AccountGroupId::from_u32(7)?;
    accounts.block_group(desk, "desk suspended".to_string())?;
    accounts.unblock_group(desk)?;
    Ok(())
}

#[test]
fn example_wiki_spot_funds_global_limit_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    // - Spot Funds: Global Limit Mode
    // This mirror is intentionally wider than the wiki snippet: it adds the
    // test harness (the fn -> Result wrapper and seed/order helpers) so the
    // example runs. Keep the shared user-code flow in sync with the wiki.
    use openpit::param::{
        AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity, Side, TradeAmount,
    };
    use openpit::pretrade::policies::{SpotFundsConfigError, SpotFundsPolicy, SpotFundsSettings};
    use openpit::pretrade::SpotFundsLimitMode;
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, FullSync, Instrument, OrderOperation, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);
    // Harness: seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000
    // notional).
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: Asset::new("USD")?,
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("1000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;

    let order = OrderOperation {
        instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
        account_id: account,
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(Quantity::from_str("10")?),
        price: Some(Price::from_str("200")?),
    };

    // Default Enforce: 2 000 notional exceeds 1 000 available - rejected.
    let rejects = engine
        .execute_pre_trade(order.clone())
        .err()
        .expect("enforce must reject insufficient funds");
    assert_eq!(rejects[0].reason, "spot funds insufficient");

    // Switch to TrackOnly: the same order now passes and reserves against
    // deficit.
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;
    engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_global_limit_mode(SpotFundsLimitMode::TrackOnly);
            Ok(())
        })?;
    engine.execute_pre_trade(order.clone())?.commit(); // available: -1 000

    // Restore Enforce: available is negative - still rejected.
    engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_global_limit_mode(SpotFundsLimitMode::Enforce);
            Ok(())
        })?;
    let rejects = engine
        .execute_pre_trade(order)
        .err()
        .expect("enforce must reject negative available");
    assert_eq!(rejects[0].reason, "spot funds insufficient");
    Ok(())
}

#[test]
fn example_wiki_spot_funds_per_account_limit_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    // - Spot Funds: Per-Account Limit Mode
    // This mirror is intentionally wider than the wiki snippet: it adds the
    // test harness (the fn -> Result wrapper and seed/order helpers) so the
    // example runs. Keep the shared user-code flow in sync with the wiki.
    use openpit::param::{
        AccountId, AdjustmentAmount, Asset, PositionSize, Price, Quantity, Side, TradeAmount,
    };
    use openpit::pretrade::policies::{SpotFundsConfigError, SpotFundsPolicy, SpotFundsSettings};
    use openpit::pretrade::SpotFundsLimitMode;
    use openpit::{
        AccountAdjustmentAmount, AccountAdjustmentBalanceOperation, AccountAdjustmentBounds,
        Engine, FullSync, Instrument, OrderOperation, SpotFundsMarketData, SpotFundsPricingSource,
        WithAccountAdjustmentAmount, WithAccountAdjustmentBalanceOperation,
        WithAccountAdjustmentBounds, WithExecutionReportFillDetails, WithExecutionReportOperation,
    };

    type SpotReport = WithExecutionReportOperation<WithExecutionReportFillDetails<()>>;
    type SpotAdjustment = WithAccountAdjustmentAmount<
        WithAccountAdjustmentBounds<
            WithAccountAdjustmentBalanceOperation<openpit::AccountAdjustmentAmount>,
        >,
    >;

    let builder = Engine::builder::<OrderOperation, SpotReport, SpotAdjustment>().full_sync();
    let policy = SpotFundsPolicy::<FullSync, FullSync>::new(
        SpotFundsSettings::new(0, SpotFundsPricingSource::Mark, [])?,
        None::<SpotFundsMarketData<FullSync>>,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    let account = AccountId::from_u64(99224416);
    // Harness: seed 1 000 USD - not enough for 10 AAPL @ 200 (= 2 000
    // notional).
    let seed = WithAccountAdjustmentAmount {
        inner: WithAccountAdjustmentBounds {
            inner: WithAccountAdjustmentBalanceOperation {
                inner: AccountAdjustmentAmount::default(),
                operation: AccountAdjustmentBalanceOperation {
                    asset: Asset::new("USD")?,
                    average_entry_price: None,
                },
            },
            bounds: AccountAdjustmentBounds::default(),
        },
        amount: AccountAdjustmentAmount {
            balance: Some(AdjustmentAmount::Absolute(PositionSize::from_str("1000")?)),
            held: None,
            incoming: None,
        },
    };
    engine.apply_account_adjustment(account, &[seed])?;

    let order = OrderOperation {
        instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
        account_id: account,
        side: Side::Buy,
        trade_amount: TradeAmount::Quantity(Quantity::from_str("10")?),
        price: Some(Price::from_str("200")?),
    };

    // Global Enforce: under-funded buy is rejected.
    let rejects = engine
        .execute_pre_trade(order.clone())
        .err()
        .expect("enforce must reject insufficient funds");
    assert_eq!(rejects[0].reason, "spot funds insufficient");

    // Pin this account to TrackOnly: per-account override wins over global
    // Enforce.
    let name = SpotFundsPolicy::<FullSync, FullSync>::NAME;
    engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_account_limit_mode(account, Some(SpotFundsLimitMode::TrackOnly));
            Ok(())
        })?;
    engine.execute_pre_trade(order.clone())?.commit(); // reservation recorded

    // Clear the per-account override: cascade falls back to global Enforce.
    engine
        .configure()
        .spot_funds::<SpotFundsConfigError>(name, |settings| {
            settings.set_account_limit_mode(account, None);
            Ok(())
        })?;
    let rejects = engine
        .execute_pre_trade(order)
        .err()
        .expect("enforce must reject after pin is cleared");
    assert_eq!(rejects[0].reason, "spot funds insufficient");
    Ok(())
}

#[test]
fn example_wiki_dynamic_policy_reconfiguration_rate_limit() -> Result<(), Box<dyn std::error::Error>>
{
    // Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    // - Retune a Built-in Policy
    let order = aapl_usd_order("100", "185");

    use std::time::Duration;

    use openpit::pretrade::policies::{
        RateLimit, RateLimitBrokerBarrier, RateLimitPolicy, RateLimitPolicyError, RateLimitSettings,
    };
    use openpit::storage::NoLocking;
    use openpit::{Engine, OrderOperation, WithExecutionReportOperation, WithFinancialImpact};

    type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;

    // Register the rate-limit policy so the engine keeps a handle to its
    // settings cell; built-in policies are configurable by name.
    let builder = Engine::builder::<OrderOperation, Report, ()>().no_sync();
    let policy = RateLimitPolicy::new(
        RateLimitSettings::new(
            [RateLimitBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                limit: RateLimit {
                    max_orders: 5,
                    window: Duration::from_secs(60),
                },
            }],
            [],
            [],
            [],
        )?,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    // The generous limit of 5 admits the first three orders. `order` is the
    // AAPL/USD order built in Getting Started.
    for _ in 0..3 {
        engine.execute_pre_trade(order.clone())?.commit();
    }

    // Tighten the broker limit to 2 at runtime, without rebuilding the engine.
    // Built-in policies register under their own name (RateLimitPolicy::NAME).
    let name = RateLimitPolicy::<NoLocking>::NAME;
    engine
        .configure()
        .rate_limit::<RateLimitPolicyError>(name, |settings| {
            settings.set_broker_barriers([RateLimitBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                limit: RateLimit {
                    max_orders: 2,
                    window: Duration::from_secs(60),
                },
            }])
        })?;

    // The next order would have passed under the old limit of 5; the new limit
    // of 2 rejects it, proving the live policy reads the retuned value.
    let rejects = engine
        .execute_pre_trade(order)
        .err()
        .expect("order beyond the tightened limit must be rejected");
    assert_eq!(rejects[0].reason, "rate limit exceeded: broker barrier");
    Ok(())
}

#[test]
fn example_wiki_dynamic_policy_reconfiguration_set_account_pnl(
) -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/
    // - Force-set Accumulated P&L
    let order = aapl_usd_order("100", "185");

    use openpit::param::{Asset, Pnl};
    use openpit::pretrade::policies::{
        PnlBoundsBrokerBarrier, PnlBoundsKillSwitchPolicy, PnlBoundsKillSwitchSettings,
    };
    use openpit::storage::NoLocking;
    use openpit::{Engine, OrderOperation, WithExecutionReportOperation, WithFinancialImpact};

    type Report = WithExecutionReportOperation<WithFinancialImpact<()>>;

    // Register the kill-switch policy so the engine keeps a handle to its
    // accumulator; built-in policies are configurable by name.
    let builder = Engine::builder::<OrderOperation, Report, ()>().no_sync();
    let policy = PnlBoundsKillSwitchPolicy::new(
        PnlBoundsKillSwitchSettings::new(
            [PnlBoundsBrokerBarrier {
                mode: openpit::pretrade::RuleMode::Reject,
                settlement_asset: Asset::new("USD")?,
                lower_bound: Some(Pnl::from_str("-100")?),
                upper_bound: None,
            }],
            [],
        )?,
        builder.storage_builder(),
    );
    let engine = builder.pre_trade(policy).build()?;

    // With no P&L history the order passes against the lower bound of -100.
    // `order` is the AAPL/USD order built in Getting Started.
    let account = order.account_id;
    engine.execute_pre_trade(order.clone())?.commit();

    // Force-set the account's accumulated P&L to -150 USD, below the bound.
    // Built-in policies register under their own name
    // (PnlBoundsKillSwitchPolicy::NAME).
    let name = PnlBoundsKillSwitchPolicy::<NoLocking>::NAME;
    engine.configure().set_account_pnl(
        name,
        account,
        Asset::new("USD")?,
        Pnl::from_str("-150")?,
    )?;

    // The next order for that account breaches the lower bound and is rejected;
    // the breach also latches an engine-level block on the account.
    let rejects = engine
        .execute_pre_trade(order)
        .err()
        .expect("order beyond the breached bound must be rejected");
    assert_eq!(
        rejects[0].reason,
        "pnl kill switch triggered: broker barrier"
    );
    Ok(())
}

#[test]
fn example_wiki_dry_run_verdict() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    // - Read the Dry-Run Verdict
    // This mirror is intentionally wider than the wiki snippet: it adds the
    // test harness (the fn -> Result wrapper and assertions) so the example
    // runs. Keep the shared user-code flow in sync with the wiki.
    use openpit::pretrade::policies::OrderValidationPolicy;

    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");

    let report = engine.execute_pre_trade_dry_run(order);
    if !report.reviews().is_empty() {
        println!("order would require a human decision before sending");
    } else if report.is_pass() {
        println!("order had no rejects or review marks in the simulation");
    } else {
        for reject in report.rejects().unwrap().iter() {
            eprintln!(
                "would reject by {} [{}]: {} ({})",
                reject.policy, reject.code, reject.reason, reject.details
            );
        }
    }
    assert!(report.is_pass());
    Ok(())
}

#[test]
fn example_wiki_dry_run_before_real_call() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    // - Use the Dry-Run Before a Real Call
    // This mirror is intentionally wider than the wiki snippet: it adds the
    // test harness (the fn -> Result wrapper and assertions) so the example
    // runs. Keep the shared user-code flow in sync with the wiki.
    use openpit::pretrade::policies::OrderValidationPolicy;

    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(OrderValidationPolicy::new())
        .build()?;
    let order = aapl_usd_order("100", "185");

    // Probe without spending any budget or creating any reservation.
    let probe = engine.execute_pre_trade_dry_run(order.clone());
    if probe.is_pass() {
        // The real call now runs with fresh state; the probe had no effect.
        engine.execute_pre_trade(order)?.commit();
    }
    Ok(())
}

#[test]
fn example_wiki_dry_run_custom_policy_hook() -> Result<(), Box<dyn std::error::Error>> {
    // Source: https://wiki.openpit.dev/Non-Mutating-Dry-Run/
    // - Read-Only Custom Start-Stage Hook
    // Keep this example in sync with the matching wiki example.
    use openpit::pretrade::{
        PolicyPreTradeResult, PostTradeContext, PreTradeContext, PreTradePolicy, Rejects,
    };
    use openpit::Mutations;

    struct MyCountingPolicy {
        count: std::cell::Cell<u64>,
    }

    impl<Order, ExecutionReport, AccountAdjustment, Sync>
        PreTradePolicy<Order, ExecutionReport, AccountAdjustment, Sync> for MyCountingPolicy
    where
        Sync: openpit::SyncMode,
    {
        fn name(&self) -> &str {
            "MyCountingPolicy"
        }

        fn check_pre_trade_start(
            &self,
            _ctx: &PreTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _order: &Order,
        ) -> Result<(), Rejects> {
            self.count.set(self.count.get() + 1); // side effect
            Ok(())
        }

        // Dry-run variant: read-only, no counter increment.
        fn check_pre_trade_start_dry_run(
            &self,
            _ctx: &PreTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _order: &Order,
        ) -> Result<(), Rejects> {
            Ok(()) // inspect state without spending budget
        }

        fn perform_pre_trade_check(
            &self,
            _ctx: &PreTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _order: &Order,
            _mutations: &mut Mutations,
        ) -> Result<Option<PolicyPreTradeResult>, Rejects> {
            Ok(None)
        }

        fn apply_execution_report(
            &self,
            _ctx: &PostTradeContext<<Sync as openpit::SyncMode>::StorageLockingPolicyFactory>,
            _report: &ExecutionReport,
        ) -> Option<openpit::PostTradeResult> {
            None
        }
    }

    let engine = Engine::builder::<OrderOperation, PitExecutionReport, ()>()
        .no_sync()
        .pre_trade(MyCountingPolicy {
            count: std::cell::Cell::new(0),
        })
        .build()?;
    let order = aapl_usd_order("10", "100");

    // Dry-run path routes through check_pre_trade_start_dry_run.
    let probe = engine.execute_pre_trade_dry_run(order.clone());
    assert!(probe.is_pass());
    // Real call path routes through check_pre_trade_start.
    engine.execute_pre_trade(order)?.commit();
    Ok(())
}
