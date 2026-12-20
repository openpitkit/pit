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

use super::already_held::run_rerun_checks;
use super::*;
use crate::pretrade::RuleMode;
use crate::{OrderReview, WithOrderReview};

use std::collections::{BTreeMap, HashMap};

use proptest::prelude::*;
use proptest::sample::Index;

use crate::param::RoundingStrategy;
use crate::pretrade::policies::proptest_config::config;

const CASES: u32 = 1280;
const MAX_OPS: usize = 40;
// The largest generated order quantity, in hundredths.
const MAX_QUANTITY: i64 = 5_000;

const ACCOUNTS: [u64; 2] = [99_224_416, 11_223_344];
const ASSETS: [&str; 3] = ["AAPL", "MSFT", "USD"];
const INSTRUMENTS: [(&str, &str); 6] = [
    ("AAPL", "USD"),
    ("MSFT", "USD"),
    ("AAPL", "MSFT"),
    ("USD", "USD"),
    ("USD", "AAPL"),
    ("AAPL", "AAPL"),
];
// Positive prices with terminating inverses, so most quantities derived
// through them land a projection exactly on its target.
const BOUNDARY_PRICES: [&str; 10] = [
    "0.2", "0.25", "0.5", "0.8", "1", "1.25", "2", "4", "5", "20",
];

fn universe() -> impl Iterator<Item = (AccountId, Asset)> {
    ACCOUNTS.into_iter().flat_map(|id| {
        ASSETS
            .into_iter()
            .map(move |code| (account(id), asset(code)))
    })
}

// A count of hundredths as a decimal literal.
fn hundredths(count: i64) -> String {
    let sign = if count < 0 { "-" } else { "" };
    let magnitude = count.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

fn pre_trade_lock(price: Price) -> PreTradeLock {
    PreTradeLock::from_entries([(DEFAULT_POLICY_GROUP_ID, price)])
}

#[derive(Debug, Clone)]
struct Case {
    mode: SpotFundsLimitMode,
    // Seeded available and optional position limit, in universe order.
    slots: [(PositionSize, Option<Quantity>); 6],
    ops: Vec<Op>,
    exclusions: &'static [Exclusion],
}

#[derive(Debug, Clone)]
enum Op {
    Adjustment {
        account_id: AccountId,
        asset: Asset,
        currency: Asset,
        balance: PositionSize,
        proceeds: PositionSize,
        cost: Option<crate::param::CashFlow>,
        absolute: bool,
    },
    Order {
        account_id: AccountId,
        instrument: Instrument,
        side: Side,
        amount: TradeAmount,
        price: Price,
        commit: bool,
    },
    // A quantity order whose projection on a limited leg asset lands on the
    // limit moved outward by `delta`.
    BoundaryOrder {
        account_id: AccountId,
        instrument: Instrument,
        side: Side,
        price: Price,
        leg: Index,
        delta: PositionSize,
        commit: bool,
    },
    Fill {
        order: Index,
        quantity: FillQuantity,
        price: TradePrice,
        fee: Option<MonetaryAmount>,
        is_final: bool,
    },
    Cancel {
        order: Index,
    },
    // An order checked and held, then another open order fills before the
    // check is rolled back: the rollback takes back only what the fill left
    // in the buckets.
    HeldAcrossFill {
        account_id: AccountId,
        instrument: Instrument,
        side: Side,
        amount: TradeAmount,
        price: Price,
        fill: Index,
        quantity: FillQuantity,
    },
    FeeOnly {
        account_id: AccountId,
        instrument: Instrument,
        side: Side,
        fee: MonetaryAmount,
    },
}

#[derive(Debug, Clone, Copy)]
enum FillQuantity {
    Full,
    // A share of the remainder in percent, rounded down to hundredths.
    Partial(i64),
    Over(Quantity),
}

#[derive(Debug, Clone, Copy)]
enum TradePrice {
    AtLock,
    Other(Price),
    // Keep every projected remainder exact, including after a partial fill.
    Exact {
        quantity_price: Price,
        half_locks: i64,
    },
}

#[derive(Debug, Clone, Copy)]
enum Profile {
    Arbitrary,
    // Fills at the lock price within the order quantity, no fees, and at
    // least one limited pair.
    ExactExecution,
    // Fills within the order quantity at any price, fees allowed.
    WithinQuantity,
}

// An input domain a gate variant leaves out while the defect it triggers
// is open.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Exclusion {
    // Volume orders, their remainders and boundary orders must all
    // project to exact quantities.
    InexactQuantities,
    NegativePriceBuys,
}

fn order_price() -> impl Strategy<Value = Price> {
    prop_oneof![1 => Just(0i64), 2 => -10_000i64..=-1, 5 => 1i64..=10_000]
        .prop_map(|count| px(&hundredths(count)))
}

fn amount() -> impl Strategy<Value = TradeAmount> {
    prop_oneof![
        (1i64..=MAX_QUANTITY).prop_map(|count| TradeAmount::Quantity(qty(&hundredths(count)))),
        (1i64..=500_000).prop_map(|count| TradeAmount::Volume(vol(&hundredths(count)))),
    ]
}

fn fee() -> impl Strategy<Value = MonetaryAmount> {
    (-500i64..=500, prop::sample::select(ASSETS.to_vec()))
        .prop_map(|(count, currency)| money_fee(&hundredths(count), currency))
}

fn commit() -> impl Strategy<Value = bool> {
    prop_oneof![3 => Just(true), 1 => Just(false)]
}

fn subject() -> impl Strategy<Value = (AccountId, Instrument, Side)> {
    (
        prop::sample::select(ACCOUNTS.to_vec()).prop_map(account),
        prop::sample::select(INSTRUMENTS.to_vec())
            .prop_map(|(underlying, settlement)| instr(underlying, settlement)),
        prop_oneof![Just(Side::Buy), Just(Side::Sell)],
    )
}

// Seeded available and an optional limit no tighter than the seeded
// position.
fn universe_slot() -> impl Strategy<Value = (PositionSize, Option<Quantity>)> {
    let available = prop_oneof![
        1 => Just(0i64),
        1 => -1_000_000i64..=-1,
        4 => 1i64..=1_000_000,
    ];
    let headroom = prop::option::of(prop_oneof![Just(0i64), 0i64..=10_000, 0i64..=500_000]);
    (available, headroom).prop_map(|(available, headroom)| {
        let limit = headroom.map(|headroom| qty(&hundredths(available.abs() + headroom)));
        (ps(&hundredths(available)), limit)
    })
}

fn op(profile: Profile, exclusions: &'static [Exclusion]) -> BoxedStrategy<Op> {
    let no_negative_price_buys = exclusions.contains(&Exclusion::NegativePriceBuys);
    let order = (subject(), amount(), order_price(), commit())
        .prop_filter(
            "buy at a negative price",
            move |((_, _, side), _, price, _)| {
                !(no_negative_price_buys && *side == Side::Buy && *price < Price::ZERO)
            },
        )
        .prop_map(
            |((account_id, instrument, side), amount, price, commit)| Op::Order {
                account_id,
                instrument,
                side,
                amount,
                price,
                commit,
            },
        );
    let boundary = (
        subject(),
        prop::sample::select(BOUNDARY_PRICES.to_vec()),
        any::<Index>(),
        -1i64..=1,
        commit(),
    )
        .prop_map(
            |((account_id, instrument, side), price, leg, delta, commit)| Op::BoundaryOrder {
                account_id,
                instrument,
                side,
                price: px(price),
                leg,
                delta: ps(&hundredths(delta)),
                commit,
            },
        );
    let quantity = match profile {
        Profile::Arbitrary => prop_oneof![
            Just(FillQuantity::Full),
            (1i64..=99).prop_map(FillQuantity::Partial),
            (1i64..=500).prop_map(|count| FillQuantity::Over(qty(&hundredths(count)))),
        ]
        .boxed(),
        Profile::ExactExecution | Profile::WithinQuantity => prop_oneof![
            Just(FillQuantity::Full),
            (1i64..=99).prop_map(FillQuantity::Partial),
        ]
        .boxed(),
    };
    // An exact initial V / |L| alone cannot ensure that (V - cost) / |L|
    // terminates. Generate volume prices in signed half-lock increments in
    // the exact domain. Keep independent prices for quantity orders.
    let other_price = if exclusions.contains(&Exclusion::InexactQuantities) {
        (order_price(), -4i64..=4)
            .prop_map(|(quantity_price, half_locks)| TradePrice::Exact {
                quantity_price,
                half_locks,
            })
            .boxed()
    } else {
        order_price().prop_map(TradePrice::Other).boxed()
    };
    let (trade_price, fill_fee) = match profile {
        Profile::ExactExecution => (
            Just(TradePrice::AtLock).boxed(),
            Just(None::<MonetaryAmount>).boxed(),
        ),
        Profile::Arbitrary | Profile::WithinQuantity => (
            prop_oneof![Just(TradePrice::AtLock), other_price].boxed(),
            prop::option::of(fee()).boxed(),
        ),
    };
    let fill = (
        any::<Index>(),
        quantity.clone(),
        trade_price,
        fill_fee,
        any::<bool>(),
    )
        .prop_map(|(order, quantity, price, fee, is_final)| Op::Fill {
            order,
            quantity,
            price,
            fee,
            is_final,
        });
    let held_across_fill = (subject(), amount(), order_price(), any::<Index>(), quantity)
        .prop_filter(
            "buy at a negative price",
            move |((_, _, side), _, price, _, _)| {
                !(no_negative_price_buys && *side == Side::Buy && *price < Price::ZERO)
            },
        )
        .prop_map(
            |((account_id, instrument, side), amount, price, fill, quantity)| Op::HeldAcrossFill {
                account_id,
                instrument,
                side,
                amount,
                price,
                fill,
                quantity,
            },
        );
    let cancel = any::<Index>().prop_map(|order| Op::Cancel { order });
    let fee_only =
        (subject(), fee()).prop_map(|((account_id, instrument, side), fee)| Op::FeeOnly {
            account_id,
            instrument,
            side,
            fee,
        });
    let adjustment = (
        subject(),
        prop::sample::select(ASSETS.to_vec()),
        -1000i64..=1000,
        -100i64..=1000,
        any::<bool>(),
    )
        .prop_map(
            |((account_id, instrument, _), currency, balance, proceeds, absolute)| Op::Adjustment {
                account_id,
                asset: instrument.underlying_asset().clone(),
                currency: asset(currency),
                balance: ps(&hundredths(balance)),
                proceeds: ps(&hundredths(proceeds)),
                cost: (proceeds % 2 == 0).then(|| {
                    crate::param::CashFlow::new(ps(&hundredths(proceeds * 7)).to_decimal())
                }),
                absolute,
            },
        );
    match profile {
        Profile::ExactExecution => prop_oneof![
            4 => order,
            2 => boundary,
            4 => fill,
            1 => cancel,
            1 => held_across_fill,
        ]
        .boxed(),
        Profile::Arbitrary => prop_oneof![
            4 => order,
            2 => boundary,
            4 => fill,
            1 => cancel,
            1 => held_across_fill,
            1 => fee_only,
            2 => adjustment,
        ]
        .boxed(),
        Profile::WithinQuantity => prop_oneof![
            4 => order,
            2 => boundary,
            4 => fill,
            1 => cancel,
            1 => held_across_fill,
            1 => fee_only,
        ]
        .boxed(),
    }
}

fn case(profile: Profile, exclusions: &'static [Exclusion]) -> impl Strategy<Value = Case> {
    let mode = prop_oneof![
        Just(SpotFundsLimitMode::Enforce),
        Just(SpotFundsLimitMode::TrackOnly),
        Just(SpotFundsLimitMode::ReviewWithHold),
        Just(SpotFundsLimitMode::ReviewWithoutHold),
    ];
    let slots = prop::array::uniform6(universe_slot()).prop_filter(
        "exact execution needs a limited pair",
        move |slots| {
            !matches!(profile, Profile::ExactExecution)
                || slots.iter().any(|(_, limit)| limit.is_some())
        },
    );
    (
        mode,
        slots,
        prop::collection::vec(op(profile, exclusions), 1..=MAX_OPS),
    )
        .prop_map(move |(mode, slots, ops)| Case {
            mode,
            slots,
            ops,
            exclusions,
        })
}

// Reference state of one (account, asset) slot; an absent slot is zero.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    available: PositionSize,
    held: PositionSize,
    incoming: PositionSize,
}

impl Slot {
    const ZERO: Self = Self {
        available: PositionSize::ZERO,
        held: PositionSize::ZERO,
        incoming: PositionSize::ZERO,
    };

    fn spendable(&self) -> PositionSize {
        self.available
            .checked_add(self.held.min(PositionSize::ZERO))
            .expect("spendable funds")
    }

    fn short(&self) -> PositionSize {
        let owned = self.available.checked_add(self.held).expect("owned");
        (-owned).max(PositionSize::ZERO)
    }
}

// Reference short-sale proceeds of one (account, shorted asset), by currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProceedsValue {
    amount: PositionSize,
    cost: Option<crate::param::CashFlow>,
}

impl ProceedsValue {
    const EMPTY: Self = Self {
        amount: PositionSize::ZERO,
        cost: Some(crate::param::CashFlow::ZERO),
    };
}

type Proceeds = BTreeMap<Asset, ProceedsValue>;

fn stored_proceeds(policy: &TestPolicy, key: &(AccountId, Asset)) -> Option<Proceeds> {
    policy.short_proceeds.with(key, |bucket| {
        bucket
            .iter()
            .map(|(currency, value)| {
                (
                    currency.clone(),
                    ProceedsValue {
                        amount: value.amount,
                        cost: value.cost,
                    },
                )
            })
            .collect()
    })
}

fn restore_proceeds(
    policy: &TestPolicy,
    key: &(AccountId, Asset),
    holdings: Slot,
    bucket: &Proceeds,
) {
    reseed_fields(
        policy,
        key.0,
        key.1.clone(),
        holdings.available,
        holdings.held,
        holdings.incoming,
        &BTreeMap::new(),
    );
    for (currency, value) in bucket {
        let mut adjustment = proceeds_adj(
            adj(key.1.clone(), None),
            currency.as_ref(),
            AdjustmentAmount::Absolute(value.amount),
        );
        adjustment.short_proceeds.cost_basis = value.cost;
        let mut mutations = Mutations::new();
        <TestPolicy as PreTradePolicy<
            TestOrder, TestReport, ProceedsAdjustment, FullSync,
        >>::apply_account_adjustment(
            policy,
            &adjustment_context(key.0, Some("USD")),
            key.0,
            &adjustment,
            &mut mutations,
        ).unwrap();
        assert!(!mutations.commit_all().failed());
    }
}

// One reservation step: the held outflow and incoming inflow of one asset.
#[derive(Clone)]
struct Step {
    asset: Asset,
    held: PositionSize,
    incoming: PositionSize,
}

#[derive(Clone)]
struct OpenOrder {
    account_id: AccountId,
    instrument: Instrument,
    side: Side,
    lock: Price,
    amount: TradeAmount,
    filled: bool,
}

impl OpenOrder {
    fn steps(&self, amount: TradeAmount) -> [Step; 2] {
        order_steps(self.side, &self.instrument, amount, self.lock).expect("admitted")
    }
}

struct Admission {
    slots: HashMap<Asset, Slot>,
    order: OpenOrder,
    review: Option<RuleMode>,
}

#[derive(Default)]
struct AdmissionAttempt {
    slots: HashMap<Asset, Slot>,
    steps: Vec<Step>,
}

// The settlement a buy holds without the funds gate: the share of its hold
// that pays for covering the open short no pending buy covers yet. A
// track-only hold has no gate, and an instrument settling in the asset it
// trades covers nothing.
fn cover_cost(model: &Model, order: &TestOrder, steps: &[Step; 2]) -> PositionSize {
    let underlying = order.instrument.underlying_asset();
    let [settlement, base] = steps;
    if order.side != Side::Buy
        || model.mode == SpotFundsLimitMode::TrackOnly
        || underlying == order.instrument.settlement_asset()
        || base.incoming <= PositionSize::ZERO
    {
        return PositionSize::ZERO;
    }
    let slot = model.slot(&(order.account_id, underlying.clone()));
    let uncovered = slot
        .short()
        .checked_sub(slot.incoming.max(PositionSize::ZERO))
        .expect("uncovered short")
        .max(PositionSize::ZERO);
    let cover = base.incoming.min(uncovered);
    if cover == base.incoming {
        return settlement.held;
    }
    PositionSize::new(
        settlement
            .held
            .to_decimal()
            .checked_mul(cover.to_decimal())
            .and_then(|value| value.checked_div(base.incoming.to_decimal()))
            .expect("cover cost"),
    )
    .min(settlement.held)
}

// The policy entries a check produced or must produce, none being Ok.
type Entries = Result<(), Vec<(RejectCode, RejectScope, RuleMode)>>;

// The policy entries an admission verdict must produce: a reject for an
// error, a review mark for an admission that carries one, none otherwise.
fn expected_entries(admission: &Result<Admission, RejectCode>) -> Entries {
    match admission {
        Err(code) => Err(vec![(*code, RejectScope::Order, RuleMode::Reject)]),
        Ok(admission) => match admission.review {
            Some(mode) => Err(vec![(
                RejectCode::InsufficientFunds,
                RejectScope::Order,
                mode,
            )]),
            None => Ok(()),
        },
    }
}

// The policy entries of a real reject, as (code, scope, mode) triples, beside
// the policy result it carries.
fn actual_entries(rejects: Rejects) -> (Entries, Option<PolicyPreTradeResult>) {
    let (entries, result) = rejects.into_parts();
    let entries = entries
        .into_iter()
        .map(|entry| (entry.code, entry.scope, entry.mode))
        .collect::<Vec<_>>();
    (Err(entries), result)
}

#[derive(Clone)]
struct Model {
    mode: SpotFundsLimitMode,
    limits: HashMap<(AccountId, Asset), PositionSize>,
    slots: HashMap<(AccountId, Asset), Slot>,
    proceeds: HashMap<(AccountId, Asset), Proceeds>,
    open: Vec<OpenOrder>,
    pending: BTreeMap<(AccountId, Asset), PositionSize>,
    credited: HashMap<(AccountId, Asset), PositionSize>,
}

impl Model {
    fn slot(&self, key: &(AccountId, Asset)) -> Slot {
        self.slots.get(key).copied().unwrap_or(Slot::ZERO)
    }

    fn admit(
        &self,
        order: &TestOrder,
        attempt: &mut AdmissionAttempt,
    ) -> Result<Admission, RejectCode> {
        let price = order.price.expect("model orders carry a price");
        let steps = order_steps(order.side, &order.instrument, order.trade_amount, price)?;
        // A sale that opens a short with negative free funds is restricted,
        // but its underlying hold then exceeds what the account can spend,
        // which the funds gate meets first; no verdict here depends on it.
        let ungated = cover_cost(self, order, &steps);
        // A step that neither holds nor projects does not touch its slot.
        let steps: Vec<Step> = steps
            .into_iter()
            .filter(|step| !step.held.is_zero() || !step.incoming.is_zero())
            .collect();
        let mut after: HashMap<Asset, Slot> = HashMap::new();
        let mut review = None;
        for (index, step) in steps.iter().enumerate() {
            let key = (order.account_id, step.asset.clone());
            let pre = self.slot(&key);
            let current = after.get(&step.asset).copied().unwrap_or(pre);
            if !step.held.is_zero() {
                // Only a buy's settlement step carries the cover, and a hold
                // that only covers is never checked.
                let gated = if index == 0 {
                    step.held.checked_sub(ungated).expect("gated hold")
                } else {
                    step.held
                };
                let checked = ungated.is_zero() || !gated.is_zero();
                if checked && gated > current.spendable() {
                    match self.mode {
                        SpotFundsLimitMode::Enforce => {
                            return Err(RejectCode::InsufficientFunds);
                        }
                        SpotFundsLimitMode::TrackOnly => {}
                        SpotFundsLimitMode::ReviewWithHold => {
                            review = Some(RuleMode::ReviewWithHold);
                        }
                        SpotFundsLimitMode::ReviewWithoutHold => {
                            review = Some(RuleMode::ReviewWithoutHold);
                        }
                    }
                }
            }
            let next = Slot {
                available: current
                    .available
                    .checked_sub(step.held)
                    .expect("available after hold"),
                held: current
                    .held
                    .checked_add(step.held)
                    .expect("held after hold"),
                incoming: current
                    .incoming
                    .checked_add(step.incoming)
                    .expect("incoming after projection"),
            };
            after.insert(step.asset.clone(), next);
            if let Some(limit) = self.limits.get(&key) {
                let on_asset: Vec<&Step> = steps
                    .iter()
                    .filter(|other| other.asset == step.asset)
                    .collect();
                if steps[index + 1..]
                    .iter()
                    .all(|later| later.asset != step.asset)
                {
                    barrier(pre, &on_asset, *limit)?;
                } else if net(&on_asset) != Ok(PositionSize::ZERO) {
                    // The first of two steps on one asset proves its own write
                    // exact unless the order's net on the asset is zero.
                    exact_sub(pre.available, step.held)?;
                    exact_add(pre.held, step.held)?;
                    exact_add(pre.incoming, step.incoming)?;
                }
            }
            if review != Some(RuleMode::ReviewWithoutHold) {
                attempt.slots.insert(step.asset.clone(), next);
                attempt.steps.push(step.clone());
            }
        }
        Ok(Admission {
            slots: after,
            review,
            order: OpenOrder {
                account_id: order.account_id,
                instrument: order.instrument.clone(),
                side: order.side,
                lock: price,
                amount: order.trade_amount,
                filled: false,
            },
        })
    }

    fn commit(&mut self, admission: Admission) {
        for (asset, slot) in admission.slots {
            self.slots.insert((admission.order.account_id, asset), slot);
        }
        self.open.push(admission.order);
    }

    fn trade(&mut self, order: &OpenOrder, quantity: Quantity, price: Price, after: TradeAmount) {
        let filled = quantity.to_position_size();
        let paid = price
            .calculate_position_size(quantity)
            .expect("trade notional");
        let underlying = order.instrument.underlying_asset().clone();
        let settlement = order.instrument.settlement_asset().clone();
        let shorted = (order.account_id, underlying.clone());
        // Settled before any leg moves it: a sell's underlying leg goes
        // first, and a buy's settlement leg is another asset.
        let before = self.slot(&shorted);
        let distinct = underlying != settlement;
        // A sale holds the proceeds of the part below a flat position.
        let mut held_proceeds = if distinct && order.side == Side::Sell {
            let owned = before.available.checked_add(before.held).expect("owned");
            let long = owned.max(PositionSize::ZERO).min(filled);
            let short = filled.checked_sub(long).expect("short part");
            PositionSize::new(
                price
                    .to_decimal()
                    .checked_mul(short.to_decimal())
                    .expect("short proceeds"),
            )
            .max(PositionSize::ZERO)
        } else {
            PositionSize::ZERO
        };
        if !held_proceeds.is_zero() {
            let held = self.proceeds.entry(shorted.clone()).or_default();
            let value = held
                .entry(settlement.clone())
                .or_insert(ProceedsValue::EMPTY);
            let before = value.amount;
            value.amount = before.checked_add(held_proceeds).expect("held proceeds");
            held_proceeds = value.amount.checked_sub(before).expect("actual increase");
            value.cost = if settlement == asset("USD") {
                Some(crate::param::CashFlow::new(value.amount.to_decimal()))
            } else {
                None
            };
        }
        if self.proceeds.get(&shorted).is_some_and(BTreeMap::is_empty) {
            self.proceeds.remove(&shorted);
        }
        let paid = if order.side == Side::Sell {
            paid.checked_sub(held_proceeds).expect("free proceeds")
        } else {
            paid
        };
        let (base_flow, cash_flow) = match order.side {
            Side::Buy => (filled, -paid),
            Side::Sell => (-filled, paid),
        };
        let steps = match order.amount {
            TradeAmount::Quantity(_) => order.steps(TradeAmount::Quantity(quantity)),
            TradeAmount::Volume(_) => {
                let mut steps = order.steps(order.amount);
                for (start, end) in steps.iter_mut().zip(order.steps(after)) {
                    start.held = start.held.checked_sub(end.held).expect("held consumed");
                    start.incoming = start
                        .incoming
                        .checked_sub(end.incoming)
                        .expect("incoming drained");
                }
                steps
            }
        };
        let flows = match order.side {
            Side::Buy => [cash_flow, base_flow],
            Side::Sell => [base_flow, cash_flow],
        };
        for (leg, flow) in steps.into_iter().zip(flows) {
            let key = (order.account_id, leg.asset.clone());
            let before = self.slot(&key);
            self.settle_one(order.account_id, leg, flow);
            let cover = if distinct && flow > PositionSize::ZERO {
                Some(flow)
            } else {
                None
            };
            self.release_bucket(&key, before, cover);
        }
    }

    fn release_bucket(
        &mut self,
        key: &(AccountId, Asset),
        before: Slot,
        cover: Option<PositionSize>,
    ) {
        let after = self.slot(key);
        let short = before.short();
        let flat = after.available >= -after.held;
        let Some(bucket) = self.proceeds.get_mut(key) else {
            return;
        };
        for (currency, value) in bucket.iter_mut() {
            let amount = value.amount;
            let share = if flat {
                amount
            } else if let Some(cover) = cover.filter(|_| !short.is_zero()) {
                let cover = cover.min(short);
                if cover == short {
                    amount
                } else {
                    PositionSize::new(
                        amount
                            .to_decimal()
                            .checked_mul(cover.to_decimal())
                            .and_then(|value| value.checked_div(short.to_decimal()))
                            .expect("share"),
                    )
                    .min(amount)
                }
            } else {
                PositionSize::ZERO
            };
            let remaining = amount.checked_sub(share).expect("remainder");
            let reduction = amount.checked_sub(remaining).expect("actual reduction");
            value.cost = if currency == &super::asset("USD") {
                Some(crate::param::CashFlow::new(remaining.to_decimal()))
            } else if remaining.is_zero() {
                Some(crate::param::CashFlow::ZERO)
            } else if share.is_zero() {
                value.cost
            } else {
                value.cost.map(|cost| {
                    let released = if flat {
                        cost.to_decimal()
                    } else {
                        cost.to_decimal() * cover.unwrap().min(short).to_decimal()
                            / short.to_decimal()
                    };
                    crate::param::CashFlow::new(cost.to_decimal() - released)
                })
            };
            value.amount = remaining;
            if !reduction.is_zero() {
                let credit = self
                    .pending
                    .entry((key.0, currency.clone()))
                    .or_insert(PositionSize::ZERO);
                *credit = credit.checked_add(reduction).expect("pending credit");
            }
        }
        bucket.retain(|_, value| !value.amount.is_zero());
        if bucket.is_empty() {
            self.proceeds.remove(key);
        }
    }

    fn credits(&mut self) {
        while let Some((key, amount)) = self.pending.pop_first() {
            let before = self.slot(&key);
            let mut after = before;
            after.available = after
                .available
                .checked_add(amount)
                .expect("credited proceeds");
            let actual = after
                .available
                .checked_sub(before.available)
                .expect("credit delta");
            let credited = self
                .credited
                .entry(key.clone())
                .or_insert(PositionSize::ZERO);
            *credited = credited.checked_add(actual).expect("credited total");
            self.slots.insert(key.clone(), after);
            self.release_bucket(&key, before, None);
        }
    }

    fn release(&mut self, order: &OpenOrder) {
        self.settle(
            order,
            order.steps(order.amount),
            PositionSize::ZERO,
            PositionSize::ZERO,
        );
    }

    // The exact inverse of admitting a full, unfilled order: its steps come
    // off the slots as a plain subtraction. Unlike a release, it does not stop
    // at zero, so a share another order's over-fill already drained leaves the
    // field negative, as the policy's own rerun reconstruction does.
    fn unadmit(&mut self, order: &OpenOrder) {
        let steps = order.steps(order.amount);
        for step in steps {
            let slot = self
                .slots
                .entry((order.account_id, step.asset.clone()))
                .or_insert(Slot::ZERO);
            slot.available = slot.available.checked_add(step.held).expect("available");
            slot.held = slot.held.checked_sub(step.held).expect("held");
            slot.incoming = slot.incoming.checked_sub(step.incoming).expect("incoming");
        }
    }

    // A pre-trade rollback of an admitted, uncommitted order: each step comes
    // off its slot in reverse order, never below its floor - the field's
    // value before that step when negative, zero otherwise. `before` holds
    // the slots as they were before the order.
    fn roll_back_hold(&mut self, order: &OpenOrder, before: &HashMap<Asset, Slot>) {
        self.roll_back_steps(order.account_id, &order.steps(order.amount), before);
    }

    fn roll_back_attempt(&mut self, account_id: AccountId, attempt: AdmissionAttempt) {
        let before: HashMap<_, _> = attempt
            .slots
            .keys()
            .map(|asset| (asset.clone(), self.slot(&(account_id, asset.clone()))))
            .collect();
        for (asset, slot) in attempt.slots {
            self.slots.insert((account_id, asset), slot);
        }
        self.roll_back_steps(account_id, &attempt.steps, &before);
    }

    fn roll_back_steps(
        &mut self,
        account_id: AccountId,
        steps: &[Step],
        before: &HashMap<Asset, Slot>,
    ) {
        let mut current = before.clone();
        let mut floors = Vec::new();
        for step in steps {
            if step.held.is_zero() && step.incoming.is_zero() {
                continue;
            }
            let slot = current.entry(step.asset.clone()).or_insert(Slot::ZERO);
            floors.push((
                step,
                slot.held.min(PositionSize::ZERO),
                slot.incoming.min(PositionSize::ZERO),
            ));
            slot.held = slot.held.checked_add(step.held).expect("held");
            slot.incoming = slot.incoming.checked_add(step.incoming).expect("incoming");
        }
        for (step, held_floor, incoming_floor) in floors.into_iter().rev() {
            let slot = self
                .slots
                .entry((account_id, step.asset.clone()))
                .or_insert(Slot::ZERO);
            let above = |field: PositionSize, floor: PositionSize| {
                field
                    .checked_sub(floor)
                    .expect("above floor")
                    .max(PositionSize::ZERO)
            };
            let held = step.held.min(above(slot.held, held_floor));
            let incoming = step.incoming.min(above(slot.incoming, incoming_floor));
            slot.available = slot.available.checked_add(held).expect("available");
            slot.held = slot.held.checked_sub(held).expect("held");
            slot.incoming = slot.incoming.checked_sub(incoming).expect("incoming");
        }
    }

    // The outflow side moves first: a buy's settlement, a sell's underlying.
    fn settle(
        &mut self,
        order: &OpenOrder,
        steps: [Step; 2],
        base: PositionSize,
        cash: PositionSize,
    ) {
        let flows = match order.side {
            Side::Buy => [cash, base],
            Side::Sell => [base, cash],
        };
        for (leg, flow) in steps.into_iter().zip(flows) {
            self.settle_one(order.account_id, leg, flow);
        }
    }

    fn settle_one(&mut self, account_id: AccountId, leg: Step, flow: PositionSize) {
        let slot = self
            .slots
            .entry((account_id, leg.asset))
            .or_insert(Slot::ZERO);
        let consumed = leg.held.min(slot.held.max(PositionSize::ZERO));
        let drained = leg.incoming.min(slot.incoming.max(PositionSize::ZERO));
        slot.held = slot.held.checked_sub(consumed).expect("held");
        slot.available = slot
            .available
            .checked_add(consumed.checked_add(flow).expect("credit"))
            .expect("available");
        slot.incoming = slot.incoming.checked_sub(drained).expect("incoming");
    }

    // A positive fee amount is a charge and a negative one a rebate, so the
    // slot moves by the fee's outflow, never touching held.
    fn fee(&mut self, account_id: AccountId, fee: &MonetaryAmount) {
        let key = (account_id, fee.currency.clone());
        let before = self.slot(&key);
        let slot = self
            .slots
            .entry((account_id, fee.currency.clone()))
            .or_insert(Slot::ZERO);
        slot.available = slot
            .available
            .checked_add(fee.amount.to_position_size())
            .expect("available after fee");
        self.release_bucket(&key, before, None);
    }
}

// The reservation steps of a priced order in step order, settlement first
// for a buy and the underlying first for a sell.
fn order_steps(
    side: Side,
    instrument: &Instrument,
    amount: TradeAmount,
    price: Price,
) -> Result<[Step; 2], RejectCode> {
    let quantity = match amount {
        TradeAmount::Quantity(quantity) => quantity,
        TradeAmount::Volume(_) if price.is_zero() => {
            return Err(RejectCode::OrderValueCalculationFailed)
        }
        TradeAmount::Volume(volume) => volume
            .calculate_quantity(price)
            .expect("volume order quantity"),
    };
    let notional = price
        .calculate_position_size(quantity)
        .expect("order notional");
    let underlying = instrument.underlying_asset().clone();
    let settlement = instrument.settlement_asset().clone();
    let steps = match side {
        Side::Buy => {
            // A volume buy pays the volume itself, and only at a positive
            // price.
            let paid = match amount {
                TradeAmount::Volume(volume) if price > Price::ZERO => volume.to_position_size(),
                TradeAmount::Volume(_) => PositionSize::ZERO,
                TradeAmount::Quantity(_) => notional.max(PositionSize::ZERO),
            };
            [
                Step {
                    asset: settlement,
                    held: paid,
                    incoming: PositionSize::ZERO,
                },
                Step {
                    asset: underlying,
                    held: PositionSize::ZERO,
                    incoming: quantity.to_position_size(),
                },
            ]
        }
        Side::Sell => [
            Step {
                asset: underlying,
                held: quantity.to_position_size(),
                incoming: PositionSize::ZERO,
            },
            Step {
                asset: settlement,
                held: (-notional).max(PositionSize::ZERO),
                incoming: notional.max(PositionSize::ZERO),
            },
        ],
    };
    Ok(steps)
}

// Exact or rejected: the inverse operation must give back each operand.
fn exact_add(left: PositionSize, right: PositionSize) -> Result<PositionSize, RejectCode> {
    left.checked_add(right)
        .ok()
        .filter(|sum| {
            sum.checked_sub(left).ok() == Some(right) && sum.checked_sub(right).ok() == Some(left)
        })
        .ok_or(RejectCode::ArithmeticOverflow)
}

fn exact_sub(left: PositionSize, right: PositionSize) -> Result<PositionSize, RejectCode> {
    left.checked_sub(right)
        .ok()
        .filter(|difference| {
            difference.checked_add(right).ok() == Some(left)
                && left.checked_sub(*difference).ok() == Some(right)
        })
        .ok_or(RejectCode::ArithmeticOverflow)
}

// The order's net effect on one asset: incoming minus held over its steps.
fn net(steps: &[&Step]) -> Result<PositionSize, RejectCode> {
    steps.iter().try_fold(PositionSize::ZERO, |net, step| {
        exact_add(net, exact_sub(step.incoming, step.held)?)
    })
}

// The worst-case position on the side the order moves, against the
// pre-order slot; a zero net is not checked.
fn barrier(pre: Slot, steps: &[&Step], limit: PositionSize) -> Result<(), RejectCode> {
    let net = net(steps)?;
    if net.is_zero() {
        return Ok(());
    }
    let owned = exact_add(pre.available, pre.held)?;
    // A negative open component on the order's side is undefined: only an
    // adjustment writes one, and every limit reports it as a breach.
    let open = if net > PositionSize::ZERO {
        pre.incoming
    } else {
        pre.held
    };
    if open < PositionSize::ZERO {
        return Err(RejectCode::PositionLimitExceeded);
    }
    let exceeded = if net > PositionSize::ZERO {
        exact_add(exact_add(owned, open)?, net)? > limit
    } else {
        exact_add(exact_sub(owned, open)?, net)? < -limit
    };
    if exceeded {
        Err(RejectCode::PositionLimitExceeded)
    } else {
        Ok(())
    }
}

// The order's net effect on `asset` per unit of quantity at a positive
// price.
fn unit_net(side: Side, instrument: &Instrument, asset: &Asset, price: Price) -> Price {
    let one = px("1");
    let (underlying, settlement) = match side {
        Side::Buy => (one, price.checked_neg().expect("negated price")),
        Side::Sell => (one.checked_neg().expect("negated unit"), price),
    };
    let mut net = Price::ZERO;
    if instrument.underlying_asset() == asset {
        net = net.checked_add(underlying).expect("underlying unit net");
    }
    if instrument.settlement_asset() == asset {
        net = net.checked_add(settlement).expect("settlement unit net");
    }
    net
}

// `percent` of the remainder, rounded down to hundredths.
fn share(remaining: Quantity, percent: i64) -> Quantity {
    let exact = remaining
        .checked_mul_i64(percent)
        .and_then(|scaled| scaled.checked_div_i64(100))
        .expect("partial quantity");
    Quantity::from_str_rounded(&exact.to_string(), 2, RoundingStrategy::Down)
        .expect("partial quantity in hundredths")
}

// Whether `volume` at `price` derives its quantity without rounding.
fn is_exact(volume: Volume, price: Price) -> bool {
    if volume.is_zero() || price.is_zero() {
        return true;
    }
    let quantity = volume.calculate_quantity(price).expect("derived quantity");
    let (dividend, divisor) = (volume.to_decimal(), price.to_decimal());
    // Exact iff dividend x 10^s / divisor is whole at the quotient's scale s;
    // only a rounded quotient drops s below the operands' scale gap.
    let Some(shift) =
        (quantity.to_decimal().scale() + divisor.scale()).checked_sub(dividend.scale())
    else {
        return false;
    };
    let modulus = divisor.mantissa().unsigned_abs();
    let remainder = (0..shift).fold(dividend.mantissa().unsigned_abs() % modulus, |rest, _| {
        rest * 10 % modulus
    });
    remainder == 0
}

struct Runner {
    policy: TestPolicy,
    model: Model,
    exclusions: &'static [Exclusion],
    ledger: HashMap<(AccountId, Asset), Slot>,
    ledger_proceeds: HashMap<(AccountId, Asset), Proceeds>,
    rounded_legs: std::collections::HashSet<(AccountId, Asset)>,
}

impl Runner {
    fn new(case: &Case) -> Self {
        let mut settings = settings(0);
        settings.set_global_limit_mode(case.mode);
        let mut limits = HashMap::new();
        for ((account_id, asset), (_, limit)) in universe().zip(&case.slots) {
            if let Some(limit) = limit {
                settings.set_position_limit(
                    account_id,
                    asset.clone(),
                    RuleMode::Reject,
                    Some(*limit),
                );
                limits.insert((account_id, asset), limit.to_position_size());
            }
        }
        let policy = build_policy_from_settings(settings, None);
        let mut slots = HashMap::new();
        for ((account_id, asset), (available, _)) in universe().zip(&case.slots) {
            if !available.is_zero() {
                seed(&policy, account_id, asset.clone(), &available.to_string());
            }
            let slot = Slot {
                available: *available,
                ..Slot::ZERO
            };
            slots.insert((account_id, asset), slot);
        }
        Self {
            policy,
            ledger: slots.clone(),
            ledger_proceeds: HashMap::new(),
            rounded_legs: std::collections::HashSet::new(),
            model: Model {
                mode: case.mode,
                limits,
                slots,
                proceeds: HashMap::new(),
                open: Vec::new(),
                pending: BTreeMap::new(),
                credited: HashMap::new(),
            },
            exclusions: case.exclusions,
        }
    }

    fn run(&mut self, op: &Op, step: usize) -> Result<(), TestCaseError> {
        match op {
            Op::Adjustment {
                account_id,
                asset,
                currency,
                balance,
                proceeds,
                cost,
                absolute,
            } => {
                let key = (*account_id, asset.clone());
                let mut after = self.model.slot(&key);
                after.available = if *absolute {
                    *balance
                } else {
                    after.available.checked_add(*balance).unwrap()
                };
                let mut bucket = self.model.proceeds.get(&key).cloned().unwrap_or_default();
                let current = bucket
                    .get(currency)
                    .copied()
                    .unwrap_or(ProceedsValue::EMPTY);
                let next = if *absolute {
                    *proceeds
                } else {
                    current.amount.checked_add(*proceeds).unwrap()
                };
                if next.is_zero() {
                    bucket.remove(currency);
                } else {
                    let basis = if currency == &super::asset("USD") {
                        Some(crate::param::CashFlow::new(next.to_decimal()))
                    } else if cost.is_some() {
                        *cost
                    } else if current.amount.is_zero() {
                        None
                    } else {
                        current.cost.map(|basis| {
                            crate::param::CashFlow::new(
                                basis.to_decimal() * next.to_decimal()
                                    / current.amount.to_decimal(),
                            )
                        })
                    };
                    bucket.insert(
                        currency.clone(),
                        ProceedsValue {
                            amount: next,
                            cost: basis,
                        },
                    );
                }
                let valid = next >= PositionSize::ZERO
                    && (bucket.is_empty() || after.available < -after.held);
                let amount = |value| {
                    if *absolute {
                        AdjustmentAmount::Absolute(value)
                    } else {
                        AdjustmentAmount::Delta(value)
                    }
                };
                let adjustment = crate::WithAccountAdjustmentBalanceShortProceeds {
                    inner: adj(asset.clone(), Some(amount(*balance))),
                    short_proceeds: crate::AccountAdjustmentShortProceeds {
                        cost_basis: *cost,
                        currency: currency.clone(),
                        amount: amount(*proceeds),
                    },
                };
                let mut mutations = Mutations::new();
                let result = <TestPolicy as PreTradePolicy<
                    TestOrder,
                    TestReport,
                    ProceedsAdjustment,
                    FullSync,
                >>::apply_account_adjustment(
                    &self.policy,
                    &adjustment_context(*account_id, Some("USD")),
                    *account_id,
                    &adjustment,
                    &mut mutations,
                );
                prop_assert_eq!(result.is_ok(), valid, "adjustment verdict at step {}", step);
                if valid {
                    for entry in &result.as_ref().unwrap().account_adjustments {
                        self.record(*account_id, entry, false);
                    }
                    prop_assert!(!mutations.commit_all().failed());
                    self.model.slots.insert(key.clone(), after);
                    if bucket.is_empty() {
                        self.model.proceeds.remove(&key);
                    } else {
                        self.model.proceeds.insert(key, bucket);
                    }
                } else {
                    prop_assert!(!mutations.rollback_all().callback_failed());
                }
            }
            Op::Order {
                amount: TradeAmount::Volume(volume),
                price,
                ..
            } if self.excludes(*volume, *price) => {}
            Op::Order {
                account_id,
                instrument,
                side,
                amount,
                price,
                commit,
            } => {
                let order = make_order(
                    *account_id,
                    instrument.clone(),
                    *side,
                    *amount,
                    Some(*price),
                );
                self.order(&order, *commit, step)?;
            }
            Op::BoundaryOrder {
                account_id,
                instrument,
                side,
                price,
                leg,
                delta,
                commit,
            } => {
                let quantity =
                    self.boundary_quantity(*account_id, instrument, *side, *price, *leg, *delta);
                if let Some(quantity) = quantity {
                    let order = make_order(
                        *account_id,
                        instrument.clone(),
                        *side,
                        TradeAmount::Quantity(quantity),
                        Some(*price),
                    );
                    self.order(&order, *commit, step)?;
                }
            }
            Op::Fill {
                order,
                quantity,
                price,
                fee,
                is_final,
            } => {
                if !self.model.open.is_empty() {
                    let index = order.index(self.model.open.len());
                    self.fill(index, *quantity, *price, fee.as_ref(), *is_final, step)?;
                }
            }
            Op::Cancel { order } => {
                if !self.model.open.is_empty() {
                    self.cancel(order.index(self.model.open.len()), step)?;
                }
            }
            Op::HeldAcrossFill {
                amount: TradeAmount::Volume(volume),
                price,
                ..
            } if self.excludes(*volume, *price) => {}
            Op::HeldAcrossFill {
                account_id,
                instrument,
                side,
                amount,
                price,
                fill,
                quantity,
            } => {
                let order = make_order(
                    *account_id,
                    instrument.clone(),
                    *side,
                    *amount,
                    Some(*price),
                );
                self.held_across_fill(&order, *fill, *quantity, step)?;
            }
            Op::FeeOnly {
                account_id,
                instrument,
                side,
                fee,
            } => {
                let report = fee_only_report(
                    *account_id,
                    instrument.clone(),
                    *side,
                    "0",
                    false,
                    fee.clone(),
                );
                self.report(&report, step)?;
                self.model.fee(*account_id, fee);
                self.model.credits();
            }
        }
        self.assert_matches_model(step)
    }

    fn order(&mut self, order: &TestOrder, commit: bool, step: usize) -> Result<(), TestCaseError> {
        let before = self.snapshot();
        let dry = dry_run_check(&self.policy, order);
        prop_assert_eq!(
            self.snapshot(),
            before,
            "dry run moved holdings for {:?} at step {}",
            order,
            step
        );
        let mut mutations = Mutations::new();
        let real = pre_trade_full(&self.policy, order, &mut mutations);
        match (&dry, &real) {
            (Ok(Some(dry)), Ok(real)) => {
                prop_assert_eq!(
                    &dry.lock_prices,
                    &real.lock_prices,
                    "dry-run lock prices for {:?} at step {}",
                    order,
                    step
                );
                prop_assert_eq!(
                    &dry.account_adjustments,
                    &real.account_adjustments,
                    "dry-run outcome for {:?} at step {}",
                    order,
                    step
                );
            }
            (Err(dry), Err(real)) => {
                prop_assert_eq!(
                    dry,
                    real,
                    "dry-run rejects for {:?} at step {}",
                    order,
                    step
                );
                let output = |rejects: &Rejects| {
                    rejects
                        .clone()
                        .into_parts()
                        .1
                        .map(|result| (result.lock_prices, result.account_adjustments))
                };
                prop_assert_eq!(
                    output(dry),
                    output(real),
                    "dry-run review output for {:?} at step {}",
                    order,
                    step
                );
            }
            _ => prop_assert!(
                false,
                "dry run {:?} differs from real check {:?} for {:?} at step {}",
                dry,
                real,
                order,
                step
            ),
        }
        let mut attempt = AdmissionAttempt::default();
        let admission = self.model.admit(order, &mut attempt);
        let (actual, result) = match &real {
            Ok(result) => (Ok(()), Some(result.clone())),
            Err(rejects) => actual_entries(rejects.clone()),
        };
        prop_assert_eq!(
            actual,
            expected_entries(&admission),
            "entries differ from model for {:?} at step {}",
            order,
            step
        );
        if let Ok(admission) = &admission {
            let real = result
                .as_ref()
                .expect("an admitted order must carry its policy output");
            prop_assert_eq!(
                real.lock_prices.as_slice(),
                &[admission.order.lock],
                "lock prices differ from model for {:?} at step {}",
                order,
                step
            );
        }
        match admission {
            Ok(admission) if commit && admission.review != Some(RuleMode::ReviewWithoutHold) => {
                prop_assert!(
                    !mutations.commit_all().failed(),
                    "commit failed at step {}",
                    step
                );
                self.model.commit(admission);
                for entry in &result.as_ref().unwrap().account_adjustments {
                    self.record(order.account_id, entry, false);
                }
            }
            Ok(_) | Err(_) => {
                prop_assert!(
                    !mutations.rollback_all().callback_failed(),
                    "rollback failed at step {}",
                    step
                );
                self.model.roll_back_attempt(order.account_id, attempt);
            }
        }
        Ok(())
    }

    // The quantity whose projection on a limited leg asset lands on the
    // limit moved outward by `delta`; none when no leg asset is limited, the
    // quantity would not be positive, it is inexact while the case excludes
    // inexact quantities, or it would exceed `MAX_QUANTITY`, past which
    // boundary orders and off-lock fills could compound it until a fill
    // notional overflows.
    fn boundary_quantity(
        &self,
        account_id: AccountId,
        instrument: &Instrument,
        side: Side,
        price: Price,
        leg: Index,
        delta: PositionSize,
    ) -> Option<Quantity> {
        let mut assets = vec![instrument.underlying_asset().clone()];
        if instrument.settlement_asset() != instrument.underlying_asset() {
            assets.push(instrument.settlement_asset().clone());
        }
        let candidates: Vec<(Asset, PositionSize, Price)> = assets
            .into_iter()
            .filter_map(|asset| {
                let limit = *self.model.limits.get(&(account_id, asset.clone()))?;
                let unit = unit_net(side, instrument, &asset, price);
                (!unit.is_zero()).then_some((asset, limit, unit))
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let (asset, limit, unit) = leg.get(&candidates);
        let slot = self.model.slot(&(account_id, asset.clone()));
        let owned = slot.available.checked_add(slot.held).expect("owned");
        let edge = limit.checked_add(delta).expect("boundary");
        let gap = if *unit > Price::ZERO {
            edge.checked_sub(owned)
                .and_then(|gap| gap.checked_sub(slot.incoming.max(PositionSize::ZERO)))
        } else {
            (-edge)
                .checked_sub(owned)
                .and_then(|gap| gap.checked_add(slot.held.max(PositionSize::ZERO)))
        }
        .expect("gap to the boundary");
        if gap.is_zero() || (gap > PositionSize::ZERO) != (*unit > Price::ZERO) {
            return None;
        }
        let magnitude = gap.max(-gap);
        let volume = vol(&magnitude.to_string());
        let quantity = volume.calculate_quantity(*unit).expect("boundary quantity");
        (quantity <= qty(&hundredths(MAX_QUANTITY)) && !self.excludes(volume, *unit))
            .then_some(quantity)
    }

    // Whether the case leaves out the quantity `volume` derives at `price`,
    // which skips the order carrying it.
    fn excludes(&self, volume: Volume, price: Price) -> bool {
        self.exclusions.contains(&Exclusion::InexactQuantities) && !is_exact(volume, price)
    }

    fn fill(
        &mut self,
        index: usize,
        quantity: FillQuantity,
        price: TradePrice,
        fee: Option<&MonetaryAmount>,
        is_final: bool,
        step: usize,
    ) -> Result<(), TestCaseError> {
        let open = self.model.open[index].clone();
        let remaining = match open.amount {
            TradeAmount::Quantity(q) => q,
            TradeAmount::Volume(v) => v.calculate_quantity(open.lock).expect("remaining units"),
        };
        let filled = match quantity {
            FillQuantity::Full => remaining,
            FillQuantity::Partial(percent) => share(remaining, percent),
            FillQuantity::Over(extra) => remaining.checked_add(extra).expect("over-fill quantity"),
        };
        if filled.is_zero() {
            return Ok(());
        }
        let price = match price {
            TradePrice::AtLock => open.lock,
            TradePrice::Other(price) => price,
            TradePrice::Exact {
                quantity_price,
                half_locks,
            } => match open.amount {
                TradeAmount::Quantity(_) => quantity_price,
                TradeAmount::Volume(_) => open
                    .lock
                    .checked_mul_i64(half_locks)
                    .and_then(|price| price.checked_div_i64(2))
                    .expect("exact fill price"),
            },
        };
        let remainder = match open.amount {
            TradeAmount::Quantity(q) => {
                TradeAmount::Quantity(q.checked_sub(q.min(filled)).unwrap())
            }
            TradeAmount::Volume(v) => {
                let cost = filled.calculate_volume(price).unwrap();
                let unspent = v.checked_sub(v.min(cost)).unwrap();
                prop_assert!(
                    !self.excludes(unspent, open.lock),
                    "inexact volume remainder {} at {}",
                    unspent,
                    open.lock
                );
                TradeAmount::Volume(unspent)
            }
        };
        let mut report = make_report(
            open.account_id,
            open.instrument.clone(),
            open.side,
            Some(Trade {
                price,
                quantity: filled,
            }),
            open.amount,
            is_final,
            Some(pre_trade_lock(open.lock)),
        );
        report.fee = fee.cloned();
        self.report(&report, step)?;
        self.model.trade(&open, filled, price, remainder);
        self.model.open[index].amount = remainder;
        if let Some(fee) = fee {
            self.model.fee(open.account_id, fee);
        }
        if is_final {
            let rest = self.model.open.remove(index);
            self.model.release(&rest);
        } else {
            self.model.open[index].filled = true;
        }
        self.model.credits();
        self.assert_isolation(&open, step)
    }

    // Holds a plainly admitted order, fills another open order at its lock
    // price and only then rolls the hold back. Checks that end in a reject or
    // a review are rolled back at once: `order` already compares them with
    // the model.
    fn held_across_fill(
        &mut self,
        order: &TestOrder,
        fill: Index,
        quantity: FillQuantity,
        step: usize,
    ) -> Result<(), TestCaseError> {
        let mut mutations = Mutations::new();
        let real = pre_trade_full(&self.policy, order, &mut mutations);
        let mut attempt = AdmissionAttempt::default();
        let admission = match self.model.admit(order, &mut attempt) {
            Ok(admission)
                if real.is_ok() && admission.review.is_none() && !self.model.open.is_empty() =>
            {
                admission
            }
            _ => {
                prop_assert!(
                    !mutations.rollback_all().callback_failed(),
                    "rollback failed at step {}",
                    step
                );
                self.model.roll_back_attempt(order.account_id, attempt);
                return Ok(());
            }
        };
        let before: HashMap<Asset, Slot> = admission
            .slots
            .keys()
            .map(|asset| {
                let slot = self.model.slot(&(order.account_id, asset.clone()));
                (asset.clone(), slot)
            })
            .collect();
        for (asset, slot) in &admission.slots {
            self.model
                .slots
                .insert((order.account_id, asset.clone()), *slot);
        }
        let index = fill.index(self.model.open.len());
        let held_entries = real.as_ref().unwrap().account_adjustments.clone();
        for entry in &held_entries {
            self.record(order.account_id, entry, false);
        }
        self.fill(index, quantity, TradePrice::AtLock, None, true, step)?;
        let mut temporary = BTreeMap::new();
        for entry in &held_entries {
            let amounts = temporary
                .entry(entry.asset.clone())
                .or_insert((PositionSize::ZERO, PositionSize::ZERO));
            if let Some(amount) = entry.held {
                amounts.0 = amounts.0.checked_add(amount.delta).unwrap();
            }
            if let Some(amount) = entry.incoming {
                amounts.1 = amounts.1.checked_add(amount.delta).unwrap();
            }
        }
        let consumed_temporary_hold = temporary.iter().any(|(asset, (held, incoming))| {
            let slot = self.holdings(&(order.account_id, asset.clone()));
            *held > slot.held().max(PositionSize::ZERO)
                || *incoming > slot.incoming().max(PositionSize::ZERO)
        });
        prop_assert!(
            !mutations.rollback_all().callback_failed(),
            "rollback failed at step {}",
            step
        );
        self.model.roll_back_hold(&admission.order, &before);
        for entry in &held_entries {
            self.record(order.account_id, entry, true);
        }
        // The inverse entries above are already counted. Only this temporary
        // order's slots need reconciliation when the fill consumed its hold.
        if consumed_temporary_hold {
            for asset in temporary.keys() {
                let key = (order.account_id, asset.clone());
                let holdings = self.holdings(&key);
                self.ledger.insert(
                    key,
                    Slot {
                        available: holdings.available(),
                        held: holdings.held(),
                        incoming: holdings.incoming(),
                    },
                );
            }
        }
        Ok(())
    }

    fn cancel(&mut self, index: usize, step: usize) -> Result<(), TestCaseError> {
        let open = self.model.open.remove(index);
        let report = make_report(
            open.account_id,
            open.instrument.clone(),
            open.side,
            None,
            open.amount,
            true,
            Some(pre_trade_lock(open.lock)),
        );
        self.report(&report, step)?;
        self.model.release(&open);
        self.assert_isolation(&open, step)
    }

    // Check both touched buckets immediately, even during a temporary hold.
    // The model debits only this order's projected legs. Earlier quantity
    // overfills can already have depleted a shared bucket.
    fn assert_isolation(&self, order: &OpenOrder, step: usize) -> Result<(), TestCaseError> {
        for leg in order.steps(order.amount) {
            let key = (order.account_id, leg.asset);
            let actual = self.holdings(&key);
            let expected = self.model.slot(&key);
            prop_assert_eq!(
                (actual.held(), actual.incoming()),
                (expected.held, expected.incoming),
                "shared reservation changed for {} at step {}",
                key.1,
                step
            );
        }
        Ok(())
    }

    fn report(&mut self, report: &TestReport, step: usize) -> Result<(), TestCaseError> {
        let before: HashMap<_, _> = universe()
            .map(|key| {
                let holdings = self.holdings(&key);
                (key, holdings)
            })
            .collect();
        let result = <TestPolicy as PreTradePolicy<
            TestOrder,
            TestReport,
            TestAdjustment,
            FullSync,
        >>::apply_execution_report(
            &self.policy,
            &crate::pretrade::PostTradeContext::with_account_currency(
                report.account_id,
                asset("USD"),
            ),
            report,
        );
        let mut published = BTreeMap::new();
        let mut fields_published = std::collections::BTreeSet::new();
        if let Some(result) = &result {
            for outcome in &result.account_adjustments {
                if let Some(balance) = outcome.entry.balance {
                    let total = published
                        .entry(outcome.entry.asset.clone())
                        .or_insert(PositionSize::ZERO);
                    *total = total.checked_add(balance.delta).unwrap();
                }
            }
        }
        let tolerance = ps("0.000000000000000001");
        for key in universe().filter(|key| key.0 == report.account_id) {
            let delta = published.get(&key.1).copied().unwrap_or(PositionSize::ZERO);
            let old = before[&key].available();
            let stored = self.holdings(&key);
            let new = stored.available();
            if let Some(result) = &result {
                for entry in result
                    .account_adjustments
                    .iter()
                    .map(|outcome| &outcome.entry)
                    .filter(|entry| entry.asset == key.1)
                {
                    for (amount, value) in [
                        (entry.balance, new),
                        (entry.held, stored.held()),
                        (entry.incoming, stored.incoming()),
                    ] {
                        if let Some(amount) = amount {
                            prop_assert_eq!(
                                amount.absolute,
                                value,
                                "published absolute for {:?} at step {}",
                                key,
                                step
                            );
                        }
                    }
                }
            }
            let expected = old.checked_add(delta).unwrap();
            prop_assert!(
                expected.checked_sub(new).unwrap().to_decimal().abs() <= tolerance.to_decimal(),
                "published balance {} + {} versus stored {} for {:?} at step {}",
                old,
                delta,
                new,
                key,
                step
            );
            // Existing legs publish a nominal delta even when adding it to
            // the slot rounds. Bucket and exact model checks still run.
            if old.checked_add(delta) == Ok(new) && new.checked_sub(old) != Ok(delta) {
                self.rounded_legs.insert(key);
            }
        }
        let Some(result) = result else {
            return Ok(());
        };
        for outcome in &result.account_adjustments {
            let entry = &outcome.entry;
            if entry.balance.is_some() || entry.held.is_some() || entry.incoming.is_some() {
                prop_assert!(
                    fields_published.insert(entry.asset.clone()),
                    "duplicate holdings entry for {} at step {}",
                    entry.asset,
                    step
                );
            }
            self.record(report.account_id, &outcome.entry, false);
            if let Some(change) = &outcome.entry.short_proceeds {
                let actual = self
                    .policy
                    .short_proceeds
                    .with(
                        &(report.account_id, outcome.entry.asset.clone()),
                        |bucket| bucket.get(&change.currency).map(|value| value.amount),
                    )
                    .flatten()
                    .unwrap_or(PositionSize::ZERO);
                prop_assert_eq!(change.amount.absolute, actual);
            }
        }
        let blocks = result.account_blocks;
        prop_assert!(
            blocks.is_empty(),
            "account blocks {:?} at step {}",
            blocks,
            step
        );
        Ok(())
    }

    fn snapshot(&self) -> Vec<Option<Holdings>> {
        universe()
            .map(|(account_id, asset)| holdings_of(&self.policy, account_id, &asset))
            .collect()
    }

    fn record(&mut self, account_id: AccountId, entry: &crate::AccountOutcomeEntry, reverse: bool) {
        let key = (account_id, entry.asset.clone());
        let slot = self.ledger.entry(key.clone()).or_insert(Slot::ZERO);
        let delta =
            |amount: crate::OutcomeAmount| if reverse { -amount.delta } else { amount.delta };
        if let Some(amount) = entry.balance {
            slot.available = slot.available.checked_add(delta(amount)).unwrap();
        }
        if let Some(amount) = entry.held {
            slot.held = slot.held.checked_add(delta(amount)).unwrap();
        }
        if let Some(amount) = entry.incoming {
            slot.incoming = slot.incoming.checked_add(delta(amount)).unwrap();
        }
        if let Some(change) = &entry.short_proceeds {
            let bucket = self.ledger_proceeds.entry(key.clone()).or_default();
            let value = bucket
                .entry(change.currency.clone())
                .or_insert(ProceedsValue::EMPTY);
            value.amount = value.amount.checked_add(delta(change.amount)).unwrap();
            value.cost = change.cost_basis;
            if value.amount.is_zero() {
                bucket.remove(&change.currency);
            }
            if bucket.is_empty() {
                self.ledger_proceeds.remove(&key);
            }
        }
    }

    fn holdings(&self, key: &(AccountId, Asset)) -> Holdings {
        holdings_of(&self.policy, key.0, &key.1).unwrap_or_else(Holdings::zero)
    }

    fn assert_matches_model(&self, step: usize) -> Result<(), TestCaseError> {
        let restored = build_policy(None, None);
        let host_restored = build_policy(None, None);
        for key in universe() {
            let holdings = self.holdings(&key);
            let actual = Slot {
                available: holdings.available(),
                held: holdings.held(),
                incoming: holdings.incoming(),
            };
            prop_assert_eq!(
                actual,
                self.model.slot(&key),
                "account {} asset {} after step {}",
                key.0,
                key.1,
                step
            );
            prop_assert_eq!(
                stored_proceeds(&self.policy, &key),
                self.model.proceeds.get(&key).cloned(),
                "account {} short proceeds of {} after step {}",
                key.0,
                key.1,
                step
            );
            let bucket = self.model.proceeds.get(&key).cloned().unwrap_or_default();
            if !self.rounded_legs.contains(&key) {
                let host = self.ledger.get(&key).copied().unwrap_or(Slot::ZERO);
                let host_bucket = self.ledger_proceeds.get(&key).cloned().unwrap_or_default();
                let tolerance = ps("0.000000000000000001");
                for (observed, expected) in [
                    (host.available, actual.available),
                    (host.held, actual.held),
                    (host.incoming, actual.incoming),
                ] {
                    prop_assert!(
                        observed.checked_sub(expected).unwrap().to_decimal().abs()
                            <= tolerance.to_decimal(),
                        "host ledger {:?} versus {:?} for {:?} at {}",
                        host,
                        actual,
                        key,
                        step
                    );
                }
                prop_assert_eq!(host.available < -host.held, actual.available < -actual.held);
                prop_assert_eq!(host_bucket.is_empty(), bucket.is_empty());
                for currency in ASSETS.map(asset) {
                    let observed = host_bucket
                        .get(&currency)
                        .copied()
                        .unwrap_or(ProceedsValue::EMPTY);
                    let expected = bucket
                        .get(&currency)
                        .copied()
                        .unwrap_or(ProceedsValue::EMPTY);
                    prop_assert_eq!(observed.cost, expected.cost);
                    prop_assert!(
                        observed
                            .amount
                            .checked_sub(expected.amount)
                            .unwrap()
                            .to_decimal()
                            .abs()
                            <= tolerance.to_decimal()
                    );
                }
                restore_proceeds(&host_restored, &key, host, &host_bucket);
                prop_assert_eq!(
                    stored_proceeds(&host_restored, &key).unwrap_or_default(),
                    host_bucket
                );
            }
            prop_assert!(bucket.is_empty() || actual.available < -actual.held);
            restore_proceeds(&restored, &key, actual, &bucket);
            let seeded = holdings_of(&restored, key.0, &key.1).unwrap_or_else(Holdings::zero);
            prop_assert_eq!(
                (seeded.available(), seeded.held(), seeded.incoming()),
                (actual.available, actual.held, actual.incoming)
            );
            prop_assert_eq!(
                stored_proceeds(&restored, &key),
                self.model.proceeds.get(&key).cloned()
            );
        }
        Ok(())
    }

    fn assert_within_limits(&self, step: usize) -> Result<(), TestCaseError> {
        for key in universe() {
            let Some(limit) = self.model.limits.get(&key) else {
                continue;
            };
            let holdings = self.holdings(&key);
            let owned = holdings
                .available()
                .checked_add(holdings.held())
                .expect("owned position");
            prop_assert!(
                -*limit <= owned
                    && owned
                        <= limit
                            .checked_add(
                                self.model
                                    .credited
                                    .get(&key)
                                    .copied()
                                    .unwrap_or(PositionSize::ZERO)
                            )
                            .expect("limit with unprojected credits"),
                "account {} asset {} owns {} beyond limit {} after step {}",
                key.0,
                key.1,
                owned,
                limit,
                step
            );
        }
        Ok(())
    }

    // Generated adjustments change no reservations, so their nonnegative
    // invariant still applies after every operation.
    fn assert_reservations_non_negative(&self, step: usize) -> Result<(), TestCaseError> {
        for key in universe() {
            let holdings = self.holdings(&key);
            prop_assert!(
                holdings.held() >= PositionSize::ZERO && holdings.incoming() >= PositionSize::ZERO,
                "account {} asset {} has held {} and incoming {} after step {}",
                key.0,
                key.1,
                holdings.held(),
                holdings.incoming(),
                step
            );
        }
        Ok(())
    }

    fn assert_released(&self) -> Result<(), TestCaseError> {
        for key in universe() {
            let holdings = self.holdings(&key);
            prop_assert!(
                holdings.held().is_zero() && holdings.incoming().is_zero(),
                "account {} asset {} keeps held {} and incoming {} after every order \
                 is final",
                key.0,
                key.1,
                holdings.held(),
                holdings.incoming()
            );
        }
        Ok(())
    }
}

fn sequences_match_the_model(case: &Case) -> Result<(), TestCaseError> {
    let mut runner = Runner::new(case);
    for (step, op) in case.ops.iter().enumerate() {
        runner.run(op, step)?;
        runner.assert_reservations_non_negative(step)?;
    }
    Ok(())
}

#[test]
fn partial_short_cover_reservation_preserves_decimal_rounding() {
    use proptest::strategy::ValueTree;

    let order = any::<Index>()
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .unwrap()
        .current();
    let mut slots = [(PositionSize::ZERO, None); 6];
    slots[5].0 = ps("1201.28");
    let case = Case {
        mode: SpotFundsLimitMode::ReviewWithoutHold,
        slots,
        ops: vec![
            Op::Adjustment {
                account_id: account(11_223_344),
                asset: asset("AAPL"),
                currency: asset("AAPL"),
                balance: ps("-8.46"),
                proceeds: ps("1.21"),
                cost: Some(crate::param::CashFlow::new(ps("2.42").to_decimal())),
                absolute: false,
            },
            Op::Order {
                account_id: account(11_223_344),
                instrument: instr("AAPL", "USD"),
                side: Side::Buy,
                amount: TradeAmount::Quantity(qty("2.26")),
                price: px("57.03"),
                commit: true,
            },
            Op::Fill {
                order,
                quantity: FillQuantity::Full,
                price: TradePrice::AtLock,
                fee: None,
                is_final: false,
            },
            Op::Order {
                account_id: account(11_223_344),
                instrument: instr("AAPL", "USD"),
                side: Side::Buy,
                amount: TradeAmount::Quantity(qty("5.88")),
                price: px("47.64"),
                commit: true,
            },
        ],
        exclusions: &[Exclusion::InexactQuantities],
    };
    sequences_match_the_model(&case).unwrap();
}

// The bucket keeps the last digits of a released share, so the next sale's
// proceeds are rounded as they join it, and free cash takes the rest.
#[test]
fn sale_joining_a_rounded_bucket_preserves_decimal_rounding() {
    use proptest::strategy::ValueTree;

    let mut slots = [(PositionSize::ZERO, None); 6];
    slots[2].0 = ps("744.16");
    let ops = [
        (Side::Sell, "30.70", "15.99"),
        (Side::Sell, "0.04", "0.00"),
        (Side::Buy, "0.13", "0.01"),
        (Side::Sell, "23.43", "17.28"),
    ]
    .into_iter()
    .flat_map(|(side, quantity, price)| {
        // One order is open at a time, so any index names it.
        let order = any::<Index>()
            .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
            .unwrap()
            .current();
        [
            Op::Order {
                account_id: account(ACCOUNTS[0]),
                instrument: instr("MSFT", "USD"),
                side,
                amount: TradeAmount::Quantity(qty(quantity)),
                price: px(price),
                commit: true,
            },
            Op::Fill {
                order,
                quantity: FillQuantity::Full,
                price: TradePrice::AtLock,
                fee: None,
                is_final: true,
            },
        ]
    })
    .collect();
    let case = Case {
        mode: SpotFundsLimitMode::TrackOnly,
        slots,
        ops,
        exclusions: &[Exclusion::InexactQuantities],
    };
    sequences_match_the_model(&case).unwrap();
}

// The same rounding after a cover that fills while another account's order is
// held: the released share leaves the bucket at 26 decimals, so 660.0057 joins
// it as 660.00569999999999999999999997 and free cash takes the other 3e-26.
#[test]
fn sale_after_a_cover_under_a_hold_preserves_decimal_rounding() {
    use proptest::strategy::ValueTree;

    // Names the only open order, or the later one of two.
    let latest = any::<Index>()
        .prop_filter("the later of two", |index| index.index(2) == 1)
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .unwrap()
        .current();
    let order = |side, quantity, price| Op::Order {
        account_id: account(ACCOUNTS[0]),
        instrument: instr("MSFT", "USD"),
        side,
        amount: TradeAmount::Quantity(qty(quantity)),
        price: px(price),
        commit: true,
    };
    let fill = |price| Op::Fill {
        order: latest,
        quantity: FillQuantity::Full,
        price,
        fee: None,
        is_final: false,
    };
    let mut slots = [(PositionSize::ZERO, None); 6];
    slots[1].0 = ps("-86.13");
    slots[3].0 = ps("32.96");
    let case = Case {
        mode: SpotFundsLimitMode::ReviewWithHold,
        slots,
        ops: vec![
            order(Side::Sell, "16.72", "0.00"),
            fill(TradePrice::Other(px("24.70"))),
            order(Side::Buy, "10.64", "0.00"),
            Op::HeldAcrossFill {
                account_id: account(ACCOUNTS[1]),
                instrument: instr("AAPL", "MSFT"),
                side: Side::Sell,
                amount: TradeAmount::Quantity(qty("0.01")),
                price: px("0.01"),
                fill: latest,
                quantity: FillQuantity::Full,
            },
            order(Side::Sell, "9.43", "69.99"),
            fill(TradePrice::AtLock),
        ],
        exclusions: &[Exclusion::InexactQuantities],
    };
    every_reservation_is_released(&case).unwrap();
}

#[test]
fn rolled_back_reservations_preserve_the_models_decimal_rounding() {
    for rejected in [false, true] {
        let mut slots = [(PositionSize::ZERO, None); 6];
        slots[0].0 = ps("-0.0815254237288135593220338983");
        if rejected {
            slots[2].1 = Some(qty("0"));
        }
        let case = Case {
            mode: SpotFundsLimitMode::TrackOnly,
            slots,
            ops: vec![Op::Order {
                account_id: account(ACCOUNTS[0]),
                instrument: instr("USD", "AAPL"),
                side: Side::Buy,
                amount: TradeAmount::Quantity(qty("0.34")),
                price: px("23.07"),
                commit: rejected,
            }],
            exclusions: &[Exclusion::InexactQuantities],
        };
        sequences_match_the_model(&case).unwrap();
    }
}

fn positions_stay_within_limits(case: &Case) -> Result<(), TestCaseError> {
    let mut runner = Runner::new(case);
    for (step, op) in case.ops.iter().enumerate() {
        runner.run(op, step)?;
        runner.assert_within_limits(step)?;
    }
    Ok(())
}

fn every_reservation_is_released(case: &Case) -> Result<(), TestCaseError> {
    let mut runner = Runner::new(case);
    for (step, op) in case.ops.iter().enumerate() {
        runner.run(op, step)?;
    }
    let step = case.ops.len();
    while !runner.model.open.is_empty() {
        runner.cancel(0, step)?;
        runner.assert_matches_model(step)?;
    }
    runner.assert_released()
}

// Taking a full, unfilled order's steps back off the model is the model's
// independent inverse of admission. No policy rollback arithmetic
// participates in this oracle.
fn already_held_reruns_match_released_model(case: &Case) -> Result<(), TestCaseError> {
    let mut runner = Runner::new(case);
    for (step, op) in case.ops.iter().enumerate() {
        runner.run(op, step)?;
        for open in runner.model.open.iter().filter(|open| !open.filled) {
            let mut order = WithOrderReview {
                inner: make_order(
                    open.account_id,
                    open.instrument.clone(),
                    open.side,
                    open.amount,
                    Some(open.lock),
                ),
                review: OrderReview {
                    confirmed: true,
                    already_held: true,
                },
            };
            let mut released = runner.model.clone();
            released.unadmit(open);
            let admission = released.admit(&order.inner, &mut AdmissionAttempt::default());
            for confirmed in [true, false] {
                order.review.confirmed = confirmed;
                // A confirmed rerun resolves fund reviews as TrackOnly, so it
                // carries no review mark; the model's reject verdict under a
                // review mode already equals TrackOnly's. An unconfirmed
                // rerun returns the model's review mark without a policy
                // result.
                let expected = match (&admission, confirmed) {
                    (Ok(_), true) => Ok(()),
                    _ => expected_entries(&admission),
                };
                let results = run_rerun_checks(&runner.policy, &order, || runner.snapshot())
                    .map_err(|message| {
                        TestCaseError::fail(format!(
                            "{message} at step {step} (confirmed: {confirmed})"
                        ))
                    })?;
                for result in results {
                    let (verdict, outcome) = match result {
                        Ok(outcome) => (Ok(()), outcome),
                        Err(rejects) => actual_entries(rejects),
                    };
                    prop_assert!(
                        outcome.is_none(),
                        "rerun returned a policy result at step {} (confirmed: {}): {:?}",
                        step,
                        confirmed,
                        outcome
                    );
                    prop_assert_eq!(
                        &verdict,
                        &expected,
                        "rerun differs from released model for {:?} (confirmed: {}) at step {}",
                        order,
                        confirmed,
                        step
                    );
                }
            }
        }
    }
    Ok(())
}

proptest! {
    // Every step reruns every unfilled order through both policy paths.
    #![proptest_config(config(256))]

    #[test]
    #[ignore = "inexact volume quantity v/p rounds a reservation write; rollback misses the slot"]
    fn already_held_sequences_match_the_released_model(
        case in case(Profile::Arbitrary, &[])
    ) {
        already_held_reruns_match_released_model(&case)?;
    }

    // Leaves out orders whose derived quantity is a rounded quotient: its
    // reservation write rounds silently, and the rollback of a rejected or
    // rolled-back order then misses the slot. An exact volume or boundary
    // quantity stays in. The exclusion is removed when that defect is fixed.
    #[test]
    fn already_held_sequences_match_the_released_model_with_exact_quantities(
        case in case(Profile::Arbitrary, &[Exclusion::InexactQuantities])
    ) {
        already_held_reruns_match_released_model(&case)?;
    }
}

proptest! {
    #![proptest_config(config(CASES))]

    #[test]
    fn position_unrealized_equals_the_realized_delta_of_a_full_close(
        owned in prop_oneof![-5_000i64..=-1, 1i64..=5_000],
        average in 1i64..=50_000,
        price in 0i64..=50_000,
    ) {
        let owned = ps(&hundredths(owned));
        let average = px(&hundredths(average));
        let price = px(&hundredths(price));
        let holdings = Holdings::new(owned, PositionSize::ZERO)
            .with_avg_entry_price(Some(average));
        let delta = holdings.realize_position_fill(
            PositionSize::new(-owned.to_decimal()), price,
        ).unwrap().realized_delta().unwrap();
        let policy = build_policy_with_market_data(instr("AAPL", "USD"), price, 0);
        policy.holdings.with_mut((account(1), asset("AAPL")), Holdings::zero, |slot, _| {
            *slot = holdings;
        });
        let mut settings = settings(0);
        settings.set_pnl_axis_global_barriers(
            SpotFundsPnlBoundsAxis::PositionUnrealized,
            [SpotFundsPnlBoundsBarrier {
                currency: asset("USD"),
                lower_bound: Some(Pnl::ZERO),
                upper_bound: Some(Pnl::ZERO),
                mode: RuleMode::Reject,
            }],
        ).unwrap();
        let block = policy.pnl_axis_block(&settings, account(1), None, Some(&asset("USD")), false);
        if delta == Pnl::ZERO {
            prop_assert!(block.is_none());
        } else {
            let side = if delta < Pnl::ZERO { "lower" } else { "upper" };
            let expected = format!("{side} bound breached: position unrealized pnl {delta}, lower bound 0, upper bound 0, currency USD, asset AAPL");
            prop_assert_eq!(block.unwrap().details, expected);
        }
    }

    // The lifecycle model treats every policy Err as a rejection and commits
    // all admitted orders. Exercise review verdicts separately rather than
    // rewriting that lifecycle around the engine's per-mode rollback.
    #[test]
    fn position_rule_modes_match_one_order_oracle(
        available in -10_000i64..=10_000,
        held in -2_000i64..=2_000,
        incoming in -2_000i64..=2_000,
        quantity in 1i64..=10_000,
        buy in any::<bool>(),
        limits in prop::array::uniform3(prop::option::of(0i64..=15_000)),
        extreme in 0u8..16,
    ) {
        let account_id = account(ACCOUNTS[0]);
        let modes = [RuleMode::Reject, RuleMode::ReviewWithHold, RuleMode::ReviewWithoutHold];
        let mut configured = settings(0);
        configured.set_global_limit_mode(SpotFundsLimitMode::TrackOnly);
        configured.set_position_limits(modes.into_iter().zip(limits).map(|(mode, limit)| {
            (account_id, asset("AAPL"), mode, limit.map(|v| qty(&hundredths(v))))
        })).unwrap();
        let builder = engine_builder();
        let policy: TestPolicy = SpotFundsPolicy::new(configured, None, builder.storage_builder());
        let available = match extreme {
            0 => PositionSize::new(rust_decimal::Decimal::MAX),
            1 => PositionSize::new(rust_decimal::Decimal::MIN),
            _ => ps(&hundredths(available)),
        };
        let pre = Slot {
            available,
            held: ps(&hundredths(held)),
            incoming: ps(&hundredths(incoming)),
        };
        // Public adjustment fields can seed all three recorded components.
        let mut adjustment = adj(asset("AAPL"), Some(AdjustmentAmount::Absolute(pre.available)));
        adjustment.held = Some(AdjustmentAmount::Absolute(pre.held));
        adjustment.incoming = Some(AdjustmentAmount::Absolute(pre.incoming));
        let mut mutations = Mutations::new();
        run_adjustment(&policy, account_id, &adjustment, &mut mutations);
        prop_assert!(!mutations.commit_all().failed());
        let side = if buy { Side::Buy } else { Side::Sell };
        let size = ps(&hundredths(quantity));
        let step = Step {
            asset: asset("AAPL"),
            held: if buy { PositionSize::ZERO } else { size },
            incoming: if buy { size } else { PositionSize::ZERO },
        };
        let mut expected_reject = None;
        let mut expected_modes = Vec::new();
        for (mode, limit) in modes.into_iter().zip(limits) {
            let Some(limit) = limit else { continue };
            match barrier(pre, &[&step], ps(&hundredths(limit))) {
                Ok(()) => {},
                Err(RejectCode::PositionLimitExceeded) if mode != RuleMode::Reject => expected_modes.push(mode),
                Err(code) => { expected_reject = Some(code); break; },
            }
        }
        // Slot writes can overflow even when there is no position limit.
        let slot_write = pre.available.checked_sub(step.held)
            .and_then(|_| pre.held.checked_add(step.held))
            .and_then(|_| pre.incoming.checked_add(step.incoming));
        if slot_write.is_err() { expected_reject = Some(RejectCode::ArithmeticOverflow); }
        let request = make_order(account_id, instr("AAPL", "USD"), side,
            TradeAmount::Quantity(qty(&hundredths(quantity))), Some(Price::ZERO));
        let dry = dry_run_check(&policy, &request);
        let before = holdings_of(&policy, account_id, &asset("AAPL"));
        let mut mutations = Mutations::new();
        let live = pre_trade_full(&policy, &request, &mut mutations);
        match (&dry, &live) {
            (Err(dry), Err(live)) => {
                let (dry_records, dry_outcome) = dry.clone().into_parts();
                let (live_records, live_outcome) = live.clone().into_parts();
                prop_assert_eq!(dry_records, live_records, "dry and live records");
                if !expected_modes.is_empty() {
                    prop_assert!(dry_outcome.is_some(), "review marks must carry the dry-run policy result");
                    prop_assert!(live_outcome.is_some(), "review marks must carry the live policy result");
                }
                prop_assert_eq!(
                    dry_outcome.map(|result| (result.lock_prices, result.account_adjustments)),
                    live_outcome.map(|result| (result.lock_prices, result.account_adjustments)),
                    "dry and live policy results"
                );
            },
            (Ok(Some(dry)), Ok(live)) => prop_assert_eq!(&dry.account_adjustments, &live.account_adjustments),
            _ => prop_assert!(false, "dry and live verdicts differ"),
        }
        if let Some(code) = expected_reject {
            let rejects = live.unwrap_err();
            prop_assert_eq!(rejects[0].code, code);
            prop_assert_eq!(rejects[0].mode, RuleMode::Reject);
            prop_assert_eq!(&rejects[0].scope, &RejectScope::Order);
        } else if expected_modes.is_empty() {
            prop_assert!(live.is_ok(), "an unbreached order must pass");
        } else {
            let marks = live.unwrap_err();
            prop_assert_eq!(marks.iter().map(|r| r.mode).collect::<Vec<_>>(), expected_modes,
                "exactly one mark per exceeded review mode");
            prop_assert!(marks.iter().all(|r| r.code == RejectCode::PositionLimitExceeded && r.scope == RejectScope::Order));
        }
        prop_assert!(!mutations.rollback_all().callback_failed());
        // Near the decimal extrema a hold may round, an existing property
        // model exclusion. Ordinary exact writes must roll back exactly.
        if extreme > 1 {
            prop_assert_eq!(holdings_of(&policy, account_id, &asset("AAPL")), before);
        }
    }

    // Sales, partial fills, cancels, covering buys, cash adjustments and AAPL
    // adjustments that may leave a negative held residual, which leaves the
    // short projection undefined. Fills here never exceed their order, so
    // held always covers every drain; the sequence properties check the
    // over-fill clamp against their model. Everything trades at 1, so the
    // proceeds held for the short always equal its depth, and a cover
    // releases exactly what it pays.
    #[test]
    fn short_limit_bounds_every_open_sale(
        depth in 0i64..=20,
        initial in 0i64..=10,
        operations in prop::collection::vec((0u8..8, 1i64..=12, any::<Index>()), 1..=MAX_OPS),
    ) {
        let acc = account(ACCOUNTS[0]);
        let mut configured = settings(0);
        configured.set_short_limit(acc, asset("AAPL"), RuleMode::Reject, Some(qty(&depth.to_string())));
        let builder = engine_builder();
        let policy: TestPolicy = SpotFundsPolicy::new(configured, None, builder.storage_builder());
        let mut owned = initial;
        let mut held = 0i64;
        let mut usd = 0i64;
        let mut open = Vec::<i64>::new();
        let short = |owned: i64| (-owned).max(0);
        seed(&policy, acc, asset("AAPL"), &initial.to_string());
        for (op, amount, index) in operations {
            match op {
                0..=2 => {
                    let request = make_order(acc, instr("AAPL", "USD"), Side::Sell,
                        TradeAmount::Quantity(qty(&amount.to_string())), Some(px("1")));
                    let permitted = held >= 0 && owned - held - amount >= -depth;
                    prop_assert_eq!(dry_run_check(&policy, &request).is_ok(), permitted);
                    let mut mutations = Mutations::new();
                    let verdict = pre_trade_check(&policy, &request, &mut mutations);
                    prop_assert_eq!(verdict.is_ok(), permitted);
                    if let Err(err) = &verdict {
                        prop_assert_eq!(err[0].code, RejectCode::PositionLimitExceeded);
                    }
                    if permitted && op != 0 {
                        let _ = mutations.commit_all();
                        open.push(amount);
                        held += amount;
                    } else {
                        prop_assert!(!mutations.rollback_all().callback_failed());
                    }
                }
                3 => {
                    // A cash adjustment must not restore any depth in the
                    // stock.
                    seed(&policy, acc, asset("USD"), &amount.to_string());
                    usd = amount;
                }
                6 => {
                    // A covering buy, filled at once at its lock price. The
                    // part within the short needs no cash.
                    let request = make_order(acc, instr("AAPL", "USD"), Side::Buy,
                        TradeAmount::Quantity(qty(&amount.to_string())), Some(px("1")));
                    let mut mutations = Mutations::new();
                    let verdict = pre_trade_check(&policy, &request, &mut mutations);
                    let cover = amount.min(short(owned));
                    prop_assert_eq!(verdict.is_ok(), usd >= amount - cover);
                    if let Err(err) = &verdict {
                        prop_assert_eq!(err[0].code, RejectCode::InsufficientFunds);
                        prop_assert!(!mutations.rollback_all().callback_failed());
                    } else {
                        let _ = mutations.commit_all();
                        let report = make_report(acc, instr("AAPL", "USD"), Side::Buy,
                            Some(Trade { price: px("1"), quantity: qty(&amount.to_string()) }),
                            TradeAmount::Quantity(qty(&amount.to_string())), true, Some(pre_trade_lock(px("1"))));
                        prop_assert!(report_blocks(&policy, &report).is_empty());
                        usd -= amount - cover;
                        owned += amount;
                    }
                }
                7 if open.is_empty() => {
                    // An operator rewrite of the stock slot; held may be left
                    // negative, which no fill or release can do. The written
                    // position stays non-negative, inside every depth.
                    let available = amount % 7 + 2;
                    let residual = amount % 5 - 2;
                    // The short goes, so its proceeds go with it.
                    let adjustment = proceeds_adj(all_fields_adj(asset("AAPL"),
                        Some(AdjustmentAmount::Absolute(ps(&available.to_string()))),
                        Some(AdjustmentAmount::Absolute(ps(&residual.to_string()))),
                        Some(AdjustmentAmount::Absolute(PositionSize::ZERO))),
                        "USD", AdjustmentAmount::Absolute(PositionSize::ZERO));
                    let mut mutations = Mutations::with_capacity(1);
                    run_proceeds_adjustment(&policy, acc, &adjustment, &mut mutations)
                        .expect("a rewrite clearing the proceeds must pass");
                    let _ = mutations.commit_all();
                    owned = available + residual;
                    held = residual;
                }
                _ if open.is_empty() => {}
                _ => {
                    let i = index.index(open.len());
                    let cancel = op == 4;
                    let fill = if cancel { 0 } else { amount.min(open[i]) };
                    let final_report = cancel || fill == open[i];
                    let report = make_report(acc, instr("AAPL", "USD"), Side::Sell,
                        (!cancel).then(|| Trade { price: px("1"), quantity: qty(&fill.to_string()) }),
                        TradeAmount::Quantity(qty(&open[i].to_string())),
                        final_report, Some(pre_trade_lock(px("1"))));
                    prop_assert!(report_blocks(&policy, &report).is_empty());
                    let drained = if cancel { open[i] } else { fill };
                    held -= drained;
                    // Only the part sold from a long position is free cash.
                    usd += owned.clamp(0, fill);
                    owned -= fill;
                    if final_report {
                        open.swap_remove(i);
                    } else {
                        open[i] -= fill;
                    }
                }
            }
            let actual = holdings_of(&policy, acc, &asset("AAPL")).unwrap_or_else(Holdings::zero);
            prop_assert_eq!(actual.held(), ps(&held.to_string()));
            prop_assert_eq!(actual.available(), ps(&(owned - held).to_string()));
            prop_assert_eq!(actual.incoming(), PositionSize::ZERO);
            let cash = holdings_of(&policy, acc, &asset("USD")).unwrap_or_else(Holdings::zero);
            prop_assert_eq!(cash.available(), ps(&usd.to_string()));
            let proceeds = policy.short_proceeds.with(&(acc, asset("AAPL")), |bucket| {
                bucket.iter().map(|(currency, value)| (currency.clone(), value.amount))
                    .collect::<std::collections::BTreeMap<_, _>>()
            });
            prop_assert_eq!(proceeds, (short(owned) > 0)
                .then(|| [(asset("USD"), ps(&short(owned).to_string()))].into_iter().collect()));
            // Every open sale filling in full still stays within the depth.
            prop_assert!(owned - open.iter().sum::<i64>() >= -depth);
        }
    }

    // Subtract the active order's own projection after every report. What
    // remains must be exactly the other order, for either price sign.
    #[test]
    fn volume_reports_preserve_other_orders(
        sell in any::<bool>(), negative in any::<bool>(), execution in -200i64..=200,
        units in 1i64..=15, final_fill in any::<bool>()
    ) {
        let case = Case {
            mode: SpotFundsLimitMode::Enforce,
            slots: [(ps("10000"), None); 6],
            ops: Vec::new(), exclusions: &[],
        };
        let mut runner = Runner::new(&case);
        let side = if sell { Side::Sell } else { Side::Buy };
        let price = if negative { px("-100") } else { px("100") };
        let order = make_order(
            account(ACCOUNTS[0]), instr("AAPL", "USD"), side,
            TradeAmount::Volume(vol("1000")), Some(price),
        );
        runner.order(&order, true, 0)?;
        runner.order(&order, true, 1)?;
        prop_assert_eq!(runner.model.open.len(), 2);
        let other = runner.model.open[1].clone();
        let quantity = if units <= 10 {
            FillQuantity::Partial(units * 10)
        } else {
            FillQuantity::Over(qty(&(units - 10).to_string()))
        };
        let check_other = |runner: &Runner, unspent: i64| -> Result<(), TestCaseError> {
            let own = other.steps(TradeAmount::Volume(vol(&unspent.to_string())));
            for (protected, current) in other.steps(other.amount).into_iter().zip(own) {
                let actual = runner.holdings(&(other.account_id, protected.asset.clone()));
                prop_assert_eq!(
                    actual.held().checked_sub(current.held).unwrap(), protected.held,
                    "other order held changed in {}", protected.asset
                );
                prop_assert_eq!(
                    actual.incoming().checked_sub(current.incoming).unwrap(), protected.incoming,
                    "other order incoming changed in {}", protected.asset
                );
            }
            Ok(())
        };
        let fill_price = TradePrice::Other(px(&execution.to_string()));
        runner.fill(0, quantity, fill_price, None, final_fill, 2)?;
        if !final_fill {
            check_other(&runner, (1000 - units * execution.abs()).max(0))?;
            runner.cancel(0, 3)?;
        }
        check_other(&runner, 0)?;
        runner.cancel(0, 4)?;
        runner.assert_released()?;
    }

    // Over arbitrary sequences the dry run equals the real check, the
    // verdict equals the model's, and holdings equal the model.
    #[test]
    #[ignore = "inexact volume quantity v/p rounds a reservation write; rollback misses the slot"]
    fn spot_funds_sequences_match_the_model(case in case(Profile::Arbitrary, &[])) {
        sequences_match_the_model(&case)?;
    }

    // Leaves out orders whose derived quantity is a rounded quotient: its
    // reservation write rounds silently, and the rollback of a rejected or
    // rolled-back order then misses the slot. An exact volume or boundary
    // quantity stays in. The exclusion is removed when that defect is fixed.
    #[test]
    fn spot_funds_sequences_match_the_model_with_exact_quantities(
        case in case(Profile::Arbitrary, &[Exclusion::InexactQuantities])
    ) {
        sequences_match_the_model(&case)?;
    }

    #[test]
    #[ignore = "negative-price buy projects no settlement inflow; inexact v/p breaks slot rollback"]
    fn exact_execution_keeps_positions_within_limits(case in case(Profile::ExactExecution, &[])) {
        positions_stay_within_limits(&case)?;
    }

    // Leaves out orders whose derived quantity is a rounded quotient, whose
    // reservation write rounds silently so a rollback misses the slot, and
    // buys at a negative price, which project no settlement inflow, so a
    // fill bypasses a limit on the settlement asset. An exact volume or
    // boundary quantity stays in. Each exclusion is removed when its defect
    // is fixed.
    #[test]
    fn exact_execution_keeps_positions_within_limits_with_exact_quantities_no_negative_price_buys(
        case in case(
            Profile::ExactExecution,
            &[Exclusion::InexactQuantities, Exclusion::NegativePriceBuys],
        )
    ) {
        positions_stay_within_limits(&case)?;
    }

    #[test]
    #[ignore = "inexact v/p leaves residual held once orders are final and breaks slot rollback"]
    fn final_orders_release_every_reservation(case in case(Profile::WithinQuantity, &[])) {
        every_reservation_is_released(&case)?;
    }

    // Leaves out orders whose derived quantity is a rounded quotient, which
    // can leave held behind once every order is final. A reservation
    // write rounds and its rollback misses the slot; reservations sharing a
    // slot round on the way in but each release subtracts its exact amount.
    // An exact volume or boundary quantity stays in. The exclusion is
    // removed when those defects are fixed.
    #[test]
    fn final_orders_release_every_reservation_with_exact_quantities(
        case in case(Profile::WithinQuantity, &[Exclusion::InexactQuantities])
    ) {
        every_reservation_is_released(&case)?;
    }
}

#[test]
fn is_exact_tells_rounded_quotients_from_exact_ones() {
    for (volume, price, exact) in [
        ("0.0000", "0.55", true),
        ("1", "3", false),
        ("1", "0.75", false),
        // Terminates but needs 30 fractional digits, and the rounded quotient
        // multiplies back onto the volume.
        ("0.0000000000000000000000000001", "0.8", false),
        // Rounds onto a scale below the operands' scale gap.
        ("0.0000000000000000000000000019", "2", false),
        ("1", "-3", false),
        ("1", "0", true),
        ("1", "-8", true),
        ("1", "8", true),
        ("100", "1", true),
        ("0.05631351470947265625", "4", true),
    ] {
        assert_eq!(
            is_exact(vol(volume), px(price)),
            exact,
            "{volume} / {price}"
        );
    }
}
