# Account adjustments

Account adjustments model non-trading changes to account state. Typical uses are
balance corrections, direct position imports, or administrative state sync.

## Balance adjustment

```python
import openpit

adjustment = openpit.AccountAdjustment(
    operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
    amount=openpit.AccountAdjustmentAmount(
        balance=openpit.param.AdjustmentAmount.absolute(
            openpit.param.PositionSize("10000"),
        ),
    ),
)

engine = (
    openpit.Engine.builder()
    .no_sync()
    .builtin(openpit.pretrade.policies.build_spot_funds())
    .build()
)
result = engine.apply_account_adjustment(
    account_id=openpit.param.AccountId.from_int(99224416),
    adjustments=[adjustment],
)
assert result.ok
assert len(result.outcomes) == 1
entry = result.outcomes[0].entry
assert entry.asset == "USD"
assert entry.balance.absolute == openpit.param.PositionSize("10000")
```

## Short-sale proceeds correction

Spot Funds holds the proceeds in another asset from the part of a sale beyond
inventory apart from free funds until the short is covered or closed. A balance
operation on the shorted asset corrects them in one currency; the engine rejects
a correction that would leave proceeds held without an open short or make them
negative.

```python
import openpit

adjustment = openpit.AccountAdjustment(
    operation=openpit.AccountAdjustmentBalanceOperation(
        asset="AAPL",
        short_proceeds=openpit.AccountAdjustmentShortProceeds(
            currency="USD",
            amount=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize("1900"),
            ),
        ),
    ),
)
```

Each change of the held proceeds is reported in
`AccountOutcomeEntry.short_proceeds`; store its account-currency `cost_basis`
with the proceeds and seed both after restart, or a cover with unknown cost
halts account P&L.

## Position adjustment

This payload requires a policy that handles position operations. Spot Funds
expects a balance asset, so send this example to a separate position policy.

```python
import openpit

adjustment = openpit.AccountAdjustment(
    operation=openpit.AccountAdjustmentPositionOperation(
        instrument=openpit.Instrument("SPX", "USD"),
        collateral_asset="USD",
        average_entry_price=openpit.param.Price("95000"),
        mode=openpit.param.PositionMode.HEDGED,
    ),
    amount=openpit.AccountAdjustmentAmount(
        balance=openpit.param.AdjustmentAmount.absolute(
            openpit.param.PositionSize("-3"),
        ),
    ),
)
```

## Policy result contract

A `Policy.apply_account_adjustment` callback returns a
`PolicyAccountAdjustmentResult` with:

- `rejects`: business rejects for the current adjustment.
- `mutations`: rollback and commit work for accepted state changes.
- `account_adjustments`: per-asset outcomes produced by the policy.
- `account_blocks`: blocks recorded only after the full batch commits.

The engine stops on the first rejected adjustment and exposes that index through
`AccountAdjustmentBatchResult.failed_index`. Business rejection is returned as
an `AccountAdjustmentBatchResult` with `ok == False` and a populated `rejects`
list; it is not raised as an exception.
