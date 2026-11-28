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

use std::fmt::{Display, Formatter};

/// Reject scope returned by policies.
///
/// # Examples
///
/// ```
/// use openpit::pretrade::RejectScope;
///
/// let scope = RejectScope::Order;
/// match scope {
///     RejectScope::Order => {
///         /* retry is safe; engine remains operational */
///     }
///     RejectScope::Account => {
///         /* halt trading until situation is resolved */
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RejectScope {
    /// Reject only the current request.
    Order,
    /// Account-level reject signal.
    ///
    /// Only effective rejects in the pre-trade stages derive an account block
    /// from this scope. Review marks never latch a block.
    /// [`crate::Engine::start_pre_trade`] and
    /// [`crate::Engine::execute_pre_trade`] record the start-stage block.
    /// [`crate::pretrade::PreTradeRequest::execute`] records the main-stage
    /// block.
    ///
    /// The public dry-run entry points
    /// [`crate::Engine::start_pre_trade_dry_run`] and
    /// [`crate::Engine::execute_pre_trade_dry_run`] report the block a real
    /// call would record, but do not record it.
    ///
    /// [`crate::Engine::apply_account_adjustment`] and
    /// [`crate::Engine::apply_execution_report`] never read this scope.
    /// Blocking on those paths is independent of this value.
    ///
    /// A block derived here stays latched until `Accounts::unblock` clears that
    /// account. Retry, replay, and time passing do not clear it.
    ///
    /// A policy that intends to reject only the current request without
    /// latching a block on the account must return [`RejectScope::Order`].
    Account,
}

/// Enforcement mode of a rule in the pre-trade start and main stages.
///
/// Both stages report evaluation failures as [`RuleMode::Reject`]. The caller
/// must inspect `reviews()` before sending an order.
///
/// In account adjustment, any entry rejects the batch and is reported as
/// [`RuleMode::Reject`]. Drop copy applies bookkeeping regardless of the mode.
/// It aborts on evaluation failures and suppresses review marks and any
/// account blocks they would otherwise trigger.
///
/// # Examples
///
/// ```
/// use openpit::pretrade::{Reject, RejectCode, RejectScope, RuleMode};
///
/// let review = Reject::new("Risk", RejectScope::Order, RejectCode::Other,
///     "human decision required", "limit needs confirmation")
///     .with_mode(RuleMode::ReviewWithoutHold);
/// assert_eq!(review.mode, RuleMode::ReviewWithoutHold);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RuleMode {
    /// Reject the order and roll back prepared mutations.
    #[default]
    Reject,
    /// Request a human decision. Keep the run's holds and policy results only
    /// if every review mark is `ReviewWithHold`.
    /// On approval, rerun with `confirmed` and add `already_held` only if Spot
    /// Funds kept its own hold in the committed review.
    /// A Spot Funds instance registered in a review mode that marked the order
    /// holds nothing. After such a first review, rerun with `confirmed` only.
    /// A review of an already-held rerun changes no Spot Funds hold.
    /// See [`super::PreTradeReservation`].
    ReviewWithHold,
    /// Request a human decision. Any `ReviewWithoutHold` mark makes the
    /// reservation discard the run's holds and policy results.
    ReviewWithoutHold,
}

impl RuleMode {
    // Keep the match exhaustive so adding a mode requires updating this list.
    pub(super) const ALL: [Self; 3] = match Self::Reject {
        Self::Reject | Self::ReviewWithHold | Self::ReviewWithoutHold => {
            [Self::Reject, Self::ReviewWithHold, Self::ReviewWithoutHold]
        }
    };

    /// Returns the stable string representation of this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reject => "Reject",
            Self::ReviewWithHold => "ReviewWithHold",
            Self::ReviewWithoutHold => "ReviewWithoutHold",
        }
    }
}

/// Standardized reject code for blocked orders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RejectCode {
    /// A mandatory order field was not provided.
    MissingRequiredField,
    /// A field format is syntactically invalid.
    InvalidFieldFormat,
    /// A field value is outside accepted domain values.
    InvalidFieldValue,
    /// The order type is not supported.
    UnsupportedOrderType,
    /// The time-in-force value is not supported.
    UnsupportedTimeInForce,
    /// A requested order attribute is unsupported.
    UnsupportedOrderAttribute,
    /// Client order ID is already in use.
    DuplicateClientOrderId,
    /// Order arrival is outside the allowed entry window.
    TooLateToEnter,
    /// Venue session is closed for trading.
    ExchangeClosed,
    /// Instrument identifier is not recognized.
    UnknownInstrument,
    /// Account identifier is not recognized.
    UnknownAccount,
    /// Venue identifier is not recognized.
    UnknownVenue,
    /// Clearing account is not recognized.
    UnknownClearingAccount,
    /// Collateral asset is not recognized.
    UnknownCollateralAsset,
    /// Available cash is not sufficient for this order.
    InsufficientFunds,
    /// Margin is insufficient for this order.
    InsufficientMargin,
    /// Position inventory is insufficient for this order.
    InsufficientPosition,
    /// Credit limit is exceeded.
    CreditLimitExceeded,
    /// A generic risk limit is exceeded.
    RiskLimitExceeded,
    /// Multiple size limits are exceeded by one order.
    OrderExceedsLimit,
    /// Quantity limit is exceeded.
    OrderQtyExceedsLimit,
    /// Notional limit is exceeded.
    OrderNotionalExceedsLimit,
    /// Position limit is exceeded.
    PositionLimitExceeded,
    /// Concentration limit is exceeded.
    ConcentrationLimitExceeded,
    /// Leverage limit is exceeded.
    LeverageLimitExceeded,
    /// Rate limit for order submissions is exceeded.
    RateLimitExceeded,
    /// PnL-based kill switch is currently triggered.
    PnlKillSwitchTriggered,
    /// Account is blocked from trading.
    AccountBlocked,
    /// Account is not authorized to place this order.
    AccountNotAuthorized,
    /// Compliance rule forbids this order.
    ComplianceRestriction,
    /// Instrument is restricted for this account or venue.
    InstrumentRestricted,
    /// Jurisdictional restriction forbids this order.
    JurisdictionRestriction,
    /// Wash-trade prevention blocked this order.
    WashTradePrevention,
    /// Self-match prevention blocked this order.
    SelfMatchPrevention,
    /// Short-sale restriction blocked this order.
    ShortSaleRestriction,
    /// Required risk configuration is missing.
    RiskConfigurationMissing,
    /// Required reference data is unavailable.
    ReferenceDataUnavailable,
    /// Order value could not be calculated.
    OrderValueCalculationFailed,
    /// Risk system is temporarily unavailable.
    SystemUnavailable,
    /// Mark price required for order evaluation is unavailable.
    MarkPriceUnavailable,
    /// Account adjustment would violate its configured bounds.
    AccountAdjustmentBoundsExceeded,
    /// Decimal arithmetic overflowed or could not represent a required exact result.
    ///
    /// Distinct from [`Self::OrderValueCalculationFailed`]: that code
    /// signals that an order value could not be produced for any
    /// reason (missing input, invalid result, division by zero),
    /// while this code is reserved for the specific case where a
    /// `checked_add`/`checked_sub`/`checked_mul` exceeded the value
    /// range of the underlying decimal representation.
    ArithmeticOverflow,
    /// Reserved discriminant for caller-defined reject classes.
    ///
    /// Use together with `Reject::with_user_data` to attach a caller-defined
    /// payload that the receiving code can decode. The SDK does not interpret
    /// this code beyond mapping it to FFI value 254.
    Custom, // FFI: reserved as 254
    /// Reject reason does not fit a more specific code.
    Other,
}

impl RejectCode {
    /// Returns whether this code means that a policy could not determine or
    /// apply the effect of a historical order.
    ///
    /// [`Engine::apply_drop_copy`](crate::Engine::apply_drop_copy) treats an
    /// evaluation failure as an atomic error. All other codes are ordinary
    /// policy verdicts: they do not prevent drop-copy from recording an order
    /// that already happened.
    ///
    /// The classification is exhaustive:
    ///
    /// - [`MissingRequiredField`](Self::MissingRequiredField) is an evaluation
    ///   failure because a policy-required input is absent.
    /// - [`UnknownInstrument`](Self::UnknownInstrument),
    ///   [`UnknownAccount`](Self::UnknownAccount),
    ///   [`UnknownVenue`](Self::UnknownVenue),
    ///   [`UnknownClearingAccount`](Self::UnknownClearingAccount), and
    ///   [`UnknownCollateralAsset`](Self::UnknownCollateralAsset) are
    ///   evaluation failures because a required domain entity cannot be
    ///   resolved.
    /// - [`RiskConfigurationMissing`](Self::RiskConfigurationMissing),
    ///   [`ReferenceDataUnavailable`](Self::ReferenceDataUnavailable),
    ///   [`OrderValueCalculationFailed`](Self::OrderValueCalculationFailed),
    ///   [`SystemUnavailable`](Self::SystemUnavailable),
    ///   [`MarkPriceUnavailable`](Self::MarkPriceUnavailable), and
    ///   [`ArithmeticOverflow`](Self::ArithmeticOverflow) are evaluation
    ///   failures because required configuration, data, computation, service,
    ///   price, or representable arithmetic result is unavailable.
    /// - [`InvalidFieldFormat`](Self::InvalidFieldFormat) and
    ///   [`InvalidFieldValue`](Self::InvalidFieldValue) are ordinary verdicts:
    ///   the policy inspected the supplied value and classified it.
    /// - [`UnsupportedOrderType`](Self::UnsupportedOrderType),
    ///   [`UnsupportedTimeInForce`](Self::UnsupportedTimeInForce), and
    ///   [`UnsupportedOrderAttribute`](Self::UnsupportedOrderAttribute) are
    ///   ordinary verdicts about understood but unsupported semantics.
    /// - [`DuplicateClientOrderId`](Self::DuplicateClientOrderId),
    ///   [`TooLateToEnter`](Self::TooLateToEnter), and
    ///   [`ExchangeClosed`](Self::ExchangeClosed) are ordinary admission
    ///   verdicts that do not prevent historical bookkeeping.
    /// - [`InsufficientFunds`](Self::InsufficientFunds),
    ///   [`InsufficientMargin`](Self::InsufficientMargin),
    ///   [`InsufficientPosition`](Self::InsufficientPosition),
    ///   [`CreditLimitExceeded`](Self::CreditLimitExceeded),
    ///   [`RiskLimitExceeded`](Self::RiskLimitExceeded),
    ///   [`OrderExceedsLimit`](Self::OrderExceedsLimit),
    ///   [`OrderQtyExceedsLimit`](Self::OrderQtyExceedsLimit),
    ///   [`OrderNotionalExceedsLimit`](Self::OrderNotionalExceedsLimit),
    ///   [`PositionLimitExceeded`](Self::PositionLimitExceeded),
    ///   [`ConcentrationLimitExceeded`](Self::ConcentrationLimitExceeded),
    ///   [`LeverageLimitExceeded`](Self::LeverageLimitExceeded), and
    ///   [`RateLimitExceeded`](Self::RateLimitExceeded) are ordinary risk
    ///   verdicts produced after evaluating the order.
    /// - [`PnlKillSwitchTriggered`](Self::PnlKillSwitchTriggered) and
    ///   [`AccountBlocked`](Self::AccountBlocked) are ordinary control
    ///   verdicts. Drop-copy may still apply bookkeeping and publish a block.
    /// - [`AccountNotAuthorized`](Self::AccountNotAuthorized),
    ///   [`ComplianceRestriction`](Self::ComplianceRestriction),
    ///   [`InstrumentRestricted`](Self::InstrumentRestricted),
    ///   [`JurisdictionRestriction`](Self::JurisdictionRestriction),
    ///   [`WashTradePrevention`](Self::WashTradePrevention),
    ///   [`SelfMatchPrevention`](Self::SelfMatchPrevention), and
    ///   [`ShortSaleRestriction`](Self::ShortSaleRestriction) are ordinary
    ///   authorization or compliance verdicts.
    /// - [`AccountAdjustmentBoundsExceeded`]
    ///   is an ordinary account-adjustment verdict, not failure to evaluate a
    ///   drop-copy order.
    /// - [`Custom`](Self::Custom) is ordinary because the SDK cannot infer its
    ///   caller-defined semantics. A custom policy that must abort drop-copy
    ///   should use a standardized evaluation-failure code.
    /// - [`Other`](Self::Other) is an ordinary fallback with no
    ///   evaluation-failure semantics.
    ///
    /// [`AccountAdjustmentBoundsExceeded`]:
    ///     Self::AccountAdjustmentBoundsExceeded
    pub const fn is_evaluation_failure(self) -> bool {
        match self {
            Self::MissingRequiredField
            | Self::UnknownInstrument
            | Self::UnknownAccount
            | Self::UnknownVenue
            | Self::UnknownClearingAccount
            | Self::UnknownCollateralAsset
            | Self::RiskConfigurationMissing
            | Self::ReferenceDataUnavailable
            | Self::OrderValueCalculationFailed
            | Self::SystemUnavailable
            | Self::MarkPriceUnavailable
            | Self::ArithmeticOverflow => true,
            Self::InvalidFieldFormat
            | Self::InvalidFieldValue
            | Self::UnsupportedOrderType
            | Self::UnsupportedTimeInForce
            | Self::UnsupportedOrderAttribute
            | Self::DuplicateClientOrderId
            | Self::TooLateToEnter
            | Self::ExchangeClosed
            | Self::InsufficientFunds
            | Self::InsufficientMargin
            | Self::InsufficientPosition
            | Self::CreditLimitExceeded
            | Self::RiskLimitExceeded
            | Self::OrderExceedsLimit
            | Self::OrderQtyExceedsLimit
            | Self::OrderNotionalExceedsLimit
            | Self::PositionLimitExceeded
            | Self::ConcentrationLimitExceeded
            | Self::LeverageLimitExceeded
            | Self::RateLimitExceeded
            | Self::PnlKillSwitchTriggered
            | Self::AccountBlocked
            | Self::AccountNotAuthorized
            | Self::ComplianceRestriction
            | Self::InstrumentRestricted
            | Self::JurisdictionRestriction
            | Self::WashTradePrevention
            | Self::SelfMatchPrevention
            | Self::ShortSaleRestriction
            | Self::AccountAdjustmentBoundsExceeded
            | Self::Custom
            | Self::Other => false,
        }
    }

    /// Returns the stable string representation of this code.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingRequiredField => "MissingRequiredField",
            Self::InvalidFieldFormat => "InvalidFieldFormat",
            Self::InvalidFieldValue => "InvalidFieldValue",
            Self::UnsupportedOrderType => "UnsupportedOrderType",
            Self::UnsupportedTimeInForce => "UnsupportedTimeInForce",
            Self::UnsupportedOrderAttribute => "UnsupportedOrderAttribute",
            Self::DuplicateClientOrderId => "DuplicateClientOrderId",
            Self::TooLateToEnter => "TooLateToEnter",
            Self::ExchangeClosed => "ExchangeClosed",
            Self::UnknownInstrument => "UnknownInstrument",
            Self::UnknownAccount => "UnknownAccount",
            Self::UnknownVenue => "UnknownVenue",
            Self::UnknownClearingAccount => "UnknownClearingAccount",
            Self::UnknownCollateralAsset => "UnknownCollateralAsset",
            Self::InsufficientFunds => "InsufficientFunds",
            Self::InsufficientMargin => "InsufficientMargin",
            Self::InsufficientPosition => "InsufficientPosition",
            Self::CreditLimitExceeded => "CreditLimitExceeded",
            Self::RiskLimitExceeded => "RiskLimitExceeded",
            Self::OrderExceedsLimit => "OrderExceedsLimit",
            Self::OrderQtyExceedsLimit => "OrderQtyExceedsLimit",
            Self::OrderNotionalExceedsLimit => "OrderNotionalExceedsLimit",
            Self::PositionLimitExceeded => "PositionLimitExceeded",
            Self::ConcentrationLimitExceeded => "ConcentrationLimitExceeded",
            Self::LeverageLimitExceeded => "LeverageLimitExceeded",
            Self::RateLimitExceeded => "RateLimitExceeded",
            Self::PnlKillSwitchTriggered => "PnlKillSwitchTriggered",
            Self::AccountBlocked => "AccountBlocked",
            Self::AccountNotAuthorized => "AccountNotAuthorized",
            Self::ComplianceRestriction => "ComplianceRestriction",
            Self::InstrumentRestricted => "InstrumentRestricted",
            Self::JurisdictionRestriction => "JurisdictionRestriction",
            Self::WashTradePrevention => "WashTradePrevention",
            Self::SelfMatchPrevention => "SelfMatchPrevention",
            Self::ShortSaleRestriction => "ShortSaleRestriction",
            Self::RiskConfigurationMissing => "RiskConfigurationMissing",
            Self::ReferenceDataUnavailable => "ReferenceDataUnavailable",
            Self::OrderValueCalculationFailed => "OrderValueCalculationFailed",
            Self::SystemUnavailable => "SystemUnavailable",
            Self::MarkPriceUnavailable => "MarkPriceUnavailable",
            Self::AccountAdjustmentBoundsExceeded => "AccountAdjustmentBoundsExceeded",
            Self::ArithmeticOverflow => "ArithmeticOverflow",
            Self::Custom => "Custom",
            Self::Other => "Other",
        }
    }
}

impl Display for RejectCode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Single rejection or review record returned by checks.
///
/// # Examples
///
/// ```
/// use openpit::pretrade::{Reject, RejectCode, RejectScope};
///
/// let reject = Reject::new(
///     "RateLimitPolicy",
///     RejectScope::Order,
///     RejectCode::RateLimitExceeded,
///     "rate limit exceeded",
///     "submitted 3 orders in 1s window, max allowed: 2",
/// );
/// assert_eq!(reject.code, RejectCode::RateLimitExceeded);
/// assert_eq!(reject.reason, "rate limit exceeded");
/// assert_eq!(
///     reject.details,
///     "submitted 3 orders in 1s window, max allowed: 2"
/// );
/// assert_eq!(reject.policy, "RateLimitPolicy");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reject {
    /// Human-readable reject reason.
    pub reason: String,
    /// Case-specific reject details.
    pub details: String,
    /// Policy name that produced the reject.
    pub policy: String,
    /// Opaque caller-defined token.
    ///
    /// The SDK never inspects, dereferences, or frees this value. Its meaning,
    /// lifetime, and thread-safety are the caller's responsibility. `0` / null
    /// means "not set". See the project Threading Contract for the full
    /// lifetime model.
    ///
    /// The token flows through every reject path the SDK exposes (start-stage,
    /// main-stage, account-adjustment, batch results) and is preserved on
    /// `Clone`.
    pub user_data: usize,
    /// Stable machine-readable reject code.
    pub code: RejectCode,
    /// Reject scope.
    pub scope: RejectScope,
    /// Enforcement mode for pre-trade start and main stages. See [`RuleMode`]
    /// for evaluation failures, account adjustments, and drop copy.
    pub mode: RuleMode,
}

impl Display for Reject {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "[{}] {}: {}",
            self.policy, self.reason, self.details
        )
    }
}

impl std::error::Error for Reject {}

/// Collection of rejects returned by [`PreTradeRequest::execute`].
///
/// Implements `Deref` to `[Reject]` for direct element access. Equality
/// compares only the reject list and deliberately ignores the attached policy
/// result, which carries reservation or drop-copy output rather than the
/// verdict.
///
/// [`PreTradeRequest::execute`]: crate::pretrade::PreTradeRequest::execute
#[derive(Clone, Debug)]
pub struct Rejects {
    rejects: Vec<Reject>,
    policy_result: Option<Box<super::PolicyPreTradeResult>>,
}

impl PartialEq for Rejects {
    fn eq(&self, other: &Self) -> bool {
        self.rejects == other.rejects
    }
}

impl Eq for Rejects {}

impl Rejects {
    /// Creates a reject collection from a vector.
    pub fn new(rejects: Vec<Reject>) -> Self {
        Self {
            rejects,
            policy_result: None,
        }
    }

    /// Attaches the policy output computed before these rejects were produced.
    ///
    /// A marks-only `Err(Rejects)` from a [`RuleMode::Reject`] instance must
    /// carry this output so the engine retains its lock prices and account
    /// adjustments. Outside drop-copy, for a review-mode instance, the engine
    /// discards the output and rolls back the instance's mutations (dry-run
    /// discards them without callbacks). Unless an evaluation failure occurs,
    /// drop-copy keeps every instance's mutations and consumes the output for
    /// every mode. Ordinary pre-trade ignores it when the collection contains
    /// an effective reject.
    pub fn with_policy_result(mut self, result: super::PolicyPreTradeResult) -> Self {
        self.policy_result = Some(Box::new(result));
        self
    }

    pub(crate) fn into_vec(self) -> Vec<Reject> {
        self.rejects
    }

    pub(crate) fn into_parts(self) -> (Vec<Reject>, Option<super::PolicyPreTradeResult>) {
        (self.rejects, self.policy_result.map(|result| *result))
    }

    pub(crate) fn into_batch_rejects(mut self) -> Self {
        for entry in &mut self.rejects {
            entry.mode = RuleMode::Reject;
        }
        self
    }

    pub(crate) fn into_classified(
        self,
        instance_mode: RuleMode,
    ) -> (
        Vec<Reject>,
        Vec<Reject>,
        Option<super::PolicyPreTradeResult>,
    ) {
        let (entries, result) = self.into_parts();
        let mut rejects = Vec::new();
        let mut reviews = Vec::new();
        for mut entry in entries {
            entry.mode = effective_rule_mode(instance_mode, entry.mode, entry.code);
            if entry.mode == RuleMode::Reject {
                rejects.push(entry);
            } else {
                reviews.push(entry);
            }
        }
        (rejects, reviews, result)
    }
}

fn effective_rule_mode(
    instance_mode: RuleMode,
    record_mode: RuleMode,
    code: RejectCode,
) -> RuleMode {
    if code.is_evaluation_failure() {
        RuleMode::Reject
    } else if record_mode == RuleMode::Reject {
        instance_mode
    } else {
        record_mode
    }
}

impl From<Reject> for Rejects {
    fn from(value: Reject) -> Self {
        Self::new(vec![value])
    }
}

impl From<Vec<Reject>> for Rejects {
    fn from(value: Vec<Reject>) -> Self {
        Self::new(value)
    }
}

impl std::ops::Deref for Rejects {
    type Target = Vec<Reject>;
    fn deref(&self) -> &Self::Target {
        &self.rejects
    }
}

impl Display for Rejects {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        for (i, reject) in self.rejects.iter().enumerate() {
            if i > 0 {
                write!(formatter, "; ")?;
            }
            Display::fmt(reject, formatter)?;
        }
        Ok(())
    }
}

impl std::error::Error for Rejects {}

/// Account-level reject record produced by policies.
///
/// Carries the same fields as [`Reject`] except scope, which is fixed to
/// [`RejectScope::Account`] on conversion. Use [`From<AccountBlock> for
/// Reject`] to obtain a full reject record.
///
/// # Examples
///
/// ```
/// use openpit::pretrade::{AccountBlock, Reject, RejectCode, RejectScope};
///
/// let block = AccountBlock::new(
///     "PnlKillSwitch",
///     RejectCode::PnlKillSwitchTriggered,
///     "daily loss limit breached",
///     "loss exceeded configured threshold",
/// );
/// let reject = Reject::from(block);
/// assert_eq!(reject.scope, RejectScope::Account);
/// assert_eq!(reject.code, RejectCode::PnlKillSwitchTriggered);
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct AccountBlock {
    /// Human-readable reject reason.
    pub reason: String,
    /// Case-specific reject details.
    pub details: String,
    /// Policy name that produced the block.
    pub policy: String,
    /// Opaque caller-defined token.
    ///
    /// The SDK never inspects, dereferences, or frees this value. Its meaning,
    /// lifetime, and thread-safety are the caller's responsibility. `0` / null
    /// means "not set". See the project Threading Contract for the full
    /// lifetime model.
    pub user_data: usize,
    /// Stable machine-readable reject code.
    pub code: RejectCode,
    /// Engine-owned provenance for a block produced from a provisional
    /// account-PnL assertion. It is deliberately absent from every public
    /// binding and constructor.
    pub(crate) provenance: Option<u64>,
}

impl PartialEq for AccountBlock {
    fn eq(&self, other: &Self) -> bool {
        self.reason == other.reason
            && self.details == other.details
            && self.policy == other.policy
            && self.user_data == other.user_data
            && self.code == other.code
    }
}

impl Eq for AccountBlock {}

impl AccountBlock {
    pub(crate) fn is_effective(&self, instance_mode: RuleMode) -> bool {
        effective_rule_mode(instance_mode, RuleMode::Reject, self.code) == RuleMode::Reject
    }

    /// Creates an account block with human-readable reason and details.
    pub fn new(
        policy: impl Into<String>,
        code: RejectCode,
        reason: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self {
            code,
            reason: reason.into(),
            details: details.into(),
            policy: policy.into(),
            user_data: 0,
            provenance: None,
        }
    }

    /// Returns a copy of this block with caller-defined opaque token.
    pub fn with_user_data(mut self, user_data: usize) -> Self {
        self.user_data = user_data;
        self
    }

    pub(crate) fn with_provenance(mut self, provenance: Option<u64>) -> Self {
        self.provenance = provenance;
        self
    }

    pub(crate) fn provenance(&self) -> Option<u64> {
        self.provenance
    }
}

impl From<AccountBlock> for Reject {
    fn from(block: AccountBlock) -> Self {
        Self {
            reason: block.reason,
            details: block.details,
            policy: block.policy,
            user_data: block.user_data,
            code: block.code,
            scope: RejectScope::Account,
            mode: RuleMode::Reject,
        }
    }
}

impl Reject {
    /// Creates a reject with human-readable reason and details in `Reject`
    /// mode.
    pub fn new(
        policy: impl Into<String>,
        scope: RejectScope,
        code: RejectCode,
        reason: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self {
            code,
            reason: reason.into(),
            details: details.into(),
            policy: policy.into(),
            user_data: 0,
            scope,
            mode: RuleMode::Reject,
        }
    }

    /// Sets the enforcement mode for pre-trade start and main stages.
    /// See [`RuleMode`] for evaluation failures, account adjustments, and drop
    /// copy.
    pub fn with_mode(mut self, mode: RuleMode) -> Self {
        self.mode = mode;
        self
    }

    /// Returns a copy of this reject with caller-defined opaque token.
    pub fn with_user_data(mut self, user_data: usize) -> Self {
        self.user_data = user_data;
        self
    }

    /// Creates an [`AccountBlock`] from this reject, substituting `code` for
    /// the original reject code. All other fields are copied verbatim.
    pub fn account_block_with_code(&self, code: RejectCode) -> AccountBlock {
        AccountBlock::new(&self.policy, code, &self.reason, &self.details)
            .with_user_data(self.user_data)
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountBlock, RejectCode, RuleMode};

    #[test]
    fn rule_mode_as_str_is_stable_for_all_values() {
        assert_eq!(RuleMode::Reject.as_str(), "Reject");
        assert_eq!(RuleMode::ReviewWithHold.as_str(), "ReviewWithHold");
        assert_eq!(RuleMode::ReviewWithoutHold.as_str(), "ReviewWithoutHold");
    }

    #[test]
    fn account_block_equality_ignores_engine_provenance() {
        let visible = AccountBlock::new("Policy", RejectCode::Other, "reason", "details");
        let provisional = visible.clone().with_provenance(Some(42));

        assert_eq!(visible, provisional);
    }

    #[test]
    fn reject_code_as_str_and_display_are_stable_for_all_values() {
        let cases = [
            (RejectCode::MissingRequiredField, "MissingRequiredField"),
            (RejectCode::InvalidFieldFormat, "InvalidFieldFormat"),
            (RejectCode::InvalidFieldValue, "InvalidFieldValue"),
            (RejectCode::UnsupportedOrderType, "UnsupportedOrderType"),
            (RejectCode::UnsupportedTimeInForce, "UnsupportedTimeInForce"),
            (
                RejectCode::UnsupportedOrderAttribute,
                "UnsupportedOrderAttribute",
            ),
            (RejectCode::DuplicateClientOrderId, "DuplicateClientOrderId"),
            (RejectCode::TooLateToEnter, "TooLateToEnter"),
            (RejectCode::ExchangeClosed, "ExchangeClosed"),
            (RejectCode::UnknownInstrument, "UnknownInstrument"),
            (RejectCode::UnknownAccount, "UnknownAccount"),
            (RejectCode::UnknownVenue, "UnknownVenue"),
            (RejectCode::UnknownClearingAccount, "UnknownClearingAccount"),
            (RejectCode::UnknownCollateralAsset, "UnknownCollateralAsset"),
            (RejectCode::InsufficientFunds, "InsufficientFunds"),
            (RejectCode::InsufficientMargin, "InsufficientMargin"),
            (RejectCode::InsufficientPosition, "InsufficientPosition"),
            (RejectCode::CreditLimitExceeded, "CreditLimitExceeded"),
            (RejectCode::RiskLimitExceeded, "RiskLimitExceeded"),
            (RejectCode::OrderExceedsLimit, "OrderExceedsLimit"),
            (RejectCode::OrderQtyExceedsLimit, "OrderQtyExceedsLimit"),
            (
                RejectCode::OrderNotionalExceedsLimit,
                "OrderNotionalExceedsLimit",
            ),
            (RejectCode::PositionLimitExceeded, "PositionLimitExceeded"),
            (
                RejectCode::ConcentrationLimitExceeded,
                "ConcentrationLimitExceeded",
            ),
            (RejectCode::LeverageLimitExceeded, "LeverageLimitExceeded"),
            (RejectCode::RateLimitExceeded, "RateLimitExceeded"),
            (RejectCode::PnlKillSwitchTriggered, "PnlKillSwitchTriggered"),
            (RejectCode::AccountBlocked, "AccountBlocked"),
            (RejectCode::AccountNotAuthorized, "AccountNotAuthorized"),
            (RejectCode::ComplianceRestriction, "ComplianceRestriction"),
            (RejectCode::InstrumentRestricted, "InstrumentRestricted"),
            (
                RejectCode::JurisdictionRestriction,
                "JurisdictionRestriction",
            ),
            (RejectCode::WashTradePrevention, "WashTradePrevention"),
            (RejectCode::SelfMatchPrevention, "SelfMatchPrevention"),
            (RejectCode::ShortSaleRestriction, "ShortSaleRestriction"),
            (
                RejectCode::RiskConfigurationMissing,
                "RiskConfigurationMissing",
            ),
            (
                RejectCode::ReferenceDataUnavailable,
                "ReferenceDataUnavailable",
            ),
            (
                RejectCode::OrderValueCalculationFailed,
                "OrderValueCalculationFailed",
            ),
            (RejectCode::SystemUnavailable, "SystemUnavailable"),
            (RejectCode::MarkPriceUnavailable, "MarkPriceUnavailable"),
            (
                RejectCode::AccountAdjustmentBoundsExceeded,
                "AccountAdjustmentBoundsExceeded",
            ),
            (RejectCode::ArithmeticOverflow, "ArithmeticOverflow"),
            (RejectCode::Custom, "Custom"),
            (RejectCode::Other, "Other"),
        ];

        for (code, expected_name) in cases {
            assert_eq!(code.as_str(), expected_name);
            assert_eq!(code.to_string(), expected_name);
        }
    }

    #[test]
    fn reject_code_evaluation_failure_classification_covers_all_values() {
        let cases = [
            (RejectCode::MissingRequiredField, true),
            (RejectCode::InvalidFieldFormat, false),
            (RejectCode::InvalidFieldValue, false),
            (RejectCode::UnsupportedOrderType, false),
            (RejectCode::UnsupportedTimeInForce, false),
            (RejectCode::UnsupportedOrderAttribute, false),
            (RejectCode::DuplicateClientOrderId, false),
            (RejectCode::TooLateToEnter, false),
            (RejectCode::ExchangeClosed, false),
            (RejectCode::UnknownInstrument, true),
            (RejectCode::UnknownAccount, true),
            (RejectCode::UnknownVenue, true),
            (RejectCode::UnknownClearingAccount, true),
            (RejectCode::UnknownCollateralAsset, true),
            (RejectCode::InsufficientFunds, false),
            (RejectCode::InsufficientMargin, false),
            (RejectCode::InsufficientPosition, false),
            (RejectCode::CreditLimitExceeded, false),
            (RejectCode::RiskLimitExceeded, false),
            (RejectCode::OrderExceedsLimit, false),
            (RejectCode::OrderQtyExceedsLimit, false),
            (RejectCode::OrderNotionalExceedsLimit, false),
            (RejectCode::PositionLimitExceeded, false),
            (RejectCode::ConcentrationLimitExceeded, false),
            (RejectCode::LeverageLimitExceeded, false),
            (RejectCode::RateLimitExceeded, false),
            (RejectCode::PnlKillSwitchTriggered, false),
            (RejectCode::AccountBlocked, false),
            (RejectCode::AccountNotAuthorized, false),
            (RejectCode::ComplianceRestriction, false),
            (RejectCode::InstrumentRestricted, false),
            (RejectCode::JurisdictionRestriction, false),
            (RejectCode::WashTradePrevention, false),
            (RejectCode::SelfMatchPrevention, false),
            (RejectCode::ShortSaleRestriction, false),
            (RejectCode::RiskConfigurationMissing, true),
            (RejectCode::ReferenceDataUnavailable, true),
            (RejectCode::OrderValueCalculationFailed, true),
            (RejectCode::SystemUnavailable, true),
            (RejectCode::MarkPriceUnavailable, true),
            (RejectCode::AccountAdjustmentBoundsExceeded, false),
            (RejectCode::ArithmeticOverflow, true),
            (RejectCode::Custom, false),
            (RejectCode::Other, false),
        ];

        for (code, expected) in cases {
            assert_eq!(code.is_evaluation_failure(), expected, "{code}");
        }
    }

    #[test]
    fn reject_display_formats_policy_reason_and_details() {
        let reject = super::Reject::new(
            "TestPolicy",
            super::RejectScope::Order,
            RejectCode::Other,
            "something went wrong",
            "extra info",
        );
        assert_eq!(
            reject.to_string(),
            "[TestPolicy] something went wrong: extra info"
        );
    }

    #[test]
    fn reject_new_sets_default_user_data() {
        let reject = super::Reject::new(
            "TestPolicy",
            super::RejectScope::Order,
            RejectCode::Other,
            "reason",
            "details",
        );
        assert_eq!(reject.user_data, 0);
        assert_eq!(reject.mode, super::RuleMode::Reject);
    }

    #[test]
    fn classification_normalizes_evaluation_failures_and_preserves_review_modes() {
        use super::{Reject, RejectScope, Rejects, RuleMode};

        let cases = [
            (RejectCode::Other, false),
            (RejectCode::InsufficientFunds, false),
            (RejectCode::RateLimitExceeded, false),
            (RejectCode::PositionLimitExceeded, false),
            (RejectCode::PnlKillSwitchTriggered, false),
            (RejectCode::MissingRequiredField, true),
            (RejectCode::UnknownInstrument, true),
            (RejectCode::UnknownAccount, true),
            (RejectCode::UnknownVenue, true),
            (RejectCode::UnknownClearingAccount, true),
            (RejectCode::UnknownCollateralAsset, true),
            (RejectCode::RiskConfigurationMissing, true),
            (RejectCode::ReferenceDataUnavailable, true),
            (RejectCode::OrderValueCalculationFailed, true),
            (RejectCode::SystemUnavailable, true),
            (RejectCode::MarkPriceUnavailable, true),
            (RejectCode::ArithmeticOverflow, true),
        ];
        for (code, evaluation_failure) in cases {
            for mode in [
                RuleMode::Reject,
                RuleMode::ReviewWithHold,
                RuleMode::ReviewWithoutHold,
            ] {
                let entry = Reject::new("Risk", RejectScope::Account, code, "reason", "details")
                    .with_mode(mode)
                    .with_user_data(42);
                let (rejects, reviews, result) =
                    Rejects::from(entry.clone()).into_classified(RuleMode::Reject);
                assert!(result.is_none());
                if evaluation_failure || mode == RuleMode::Reject {
                    assert_eq!(rejects, vec![entry.with_mode(RuleMode::Reject)]);
                    assert!(reviews.is_empty());
                } else {
                    assert!(rejects.is_empty());
                    assert_eq!(reviews, vec![entry]);
                }
            }
        }
    }

    #[test]
    fn account_block_conversion_always_rejects() {
        let block =
            super::AccountBlock::new("Risk", RejectCode::AccountBlocked, "reason", "details")
                .with_user_data(42);
        let reject = super::Reject::from(block);
        assert_eq!(reject.mode, super::RuleMode::Reject);
        assert_eq!(reject.scope, super::RejectScope::Account);
        assert_eq!(reject.user_data, 42);
    }

    #[test]
    fn reject_with_user_data_overrides_default_payload() {
        let reject = super::Reject::new(
            "TestPolicy",
            super::RejectScope::Order,
            RejectCode::Other,
            "reason",
            "details",
        )
        .with_user_data(42usize);
        assert_eq!(reject.user_data, 42usize);
    }

    #[test]
    fn rejects_deref_gives_slice_access() {
        let rejects = super::Rejects::new(vec![super::Reject::new(
            "P",
            super::RejectScope::Order,
            RejectCode::Other,
            "r",
            "d",
        )]);
        assert_eq!(rejects.len(), 1);
        assert_eq!(rejects[0].policy, "P");
    }

    #[test]
    fn rejects_display_single() {
        let rejects = super::Rejects::new(vec![super::Reject::new(
            "P",
            super::RejectScope::Order,
            RejectCode::Other,
            "reason",
            "details",
        )]);
        assert_eq!(rejects.to_string(), "[P] reason: details");
    }

    #[test]
    fn rejects_display_multiple_joined_with_separator() {
        let rejects = super::Rejects::new(vec![
            super::Reject::new(
                "P1",
                super::RejectScope::Order,
                RejectCode::Other,
                "r1",
                "d1",
            ),
            super::Reject::new(
                "P2",
                super::RejectScope::Account,
                RejectCode::Other,
                "r2",
                "d2",
            ),
        ]);
        assert_eq!(rejects.to_string(), "[P1] r1: d1; [P2] r2: d2");
    }

    #[test]
    fn rejects_display_empty_produces_empty_string() {
        let rejects = super::Rejects::new(vec![]);
        assert_eq!(rejects.to_string(), "");
    }

    #[test]
    fn rejects_display_propagates_error_from_reject_fmt() {
        use std::fmt;
        use std::fmt::Write;

        struct ImmediateFailWriter;
        impl Write for ImmediateFailWriter {
            fn write_str(&mut self, _: &str) -> fmt::Result {
                Err(fmt::Error)
            }
        }

        let rejects = super::Rejects::new(vec![super::Reject::new(
            "P",
            super::RejectScope::Order,
            RejectCode::Other,
            "r",
            "d",
        )]);
        assert!(fmt::write(&mut ImmediateFailWriter, format_args!("{rejects}")).is_err());
    }

    #[test]
    fn rejects_display_propagates_write_error() {
        use std::fmt;
        use std::fmt::Write;

        struct FailOnSeparator;
        impl Write for FailOnSeparator {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                if s == "; " {
                    Err(fmt::Error)
                } else {
                    Ok(())
                }
            }
        }

        let rejects = super::Rejects::new(vec![
            super::Reject::new("P", super::RejectScope::Order, RejectCode::Other, "r", "d"),
            super::Reject::new("P", super::RejectScope::Order, RejectCode::Other, "r", "d"),
        ]);
        assert!(fmt::write(&mut FailOnSeparator, format_args!("{rejects}")).is_err());
    }
}
