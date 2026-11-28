# Errors and rejects

OpenPit separates business rejects from API errors.

## Business rejects

Policy rejects are expected outcomes. They are returned in result objects:

- `StartResult.rejects`
- `ExecuteResult.rejects`
- `AccountAdjustmentBatchResult.rejects`

Each reject contains a stable code, reason, details, policy name, scope,
effective mode, and an optional `user_data` token. Reviews appear in
`StartResult.reviews` and `ExecuteResult.reviews`. Evaluation failures always
appear as rejects.

```python
import openpit
import openpit.pretrade.policies

engine = (
    openpit.Engine.builder()
    .no_sync()
    .builtin(openpit.pretrade.policies.build_order_validation())
    .build()
)
order = openpit.Order(
    operation=openpit.OrderOperation(
        instrument=openpit.Instrument("AAPL", "USD"),
        account_id=openpit.param.AccountId.from_int(99224416),
        side=openpit.param.Side.BUY,
        # Order validation rejects a zero quantity.
        trade_amount=openpit.param.TradeAmount.quantity("0"),
        price=openpit.param.Price("185"),
    ),
)

result = engine.execute_pre_trade(order=order)
if not result:
    for reject in result.rejects:
        print(reject.policy, reject.code, reject.reason)
else:
    result.reservation.rollback()
```

## Exceptions

Exceptions are reserved for invalid API usage or unexpected callback failures.
Common cases include:

- `TypeError` for wrong wrapper types, such as raw `int` account IDs.
- `ValueError` for invalid domain values, such as empty assets.
- `RuntimeError` for lifecycle misuse, such as executing a request twice.
- `RejectError` for callback-level failures surfaced by the binding.

Return an iterable of `PolicyReject` objects at the start stage or
`PolicyPreTradeResult.reject(...)` at the main stage for normal risk decisions.
Omit `mode` on `PolicyReject` to use `RuleMode.REJECT`. Passing `mode=None`
raises `ValueError`. The builder's instance mode can turn an ordinary policy
reject into a review mark.

## `AccountBlockError`

Raised by the fallible admin account-blocking methods on `engine.accounts()`:
`replace_block_reason`, `block_group`, `unblock_group`, and
`replace_group_block_reason`.

`AccountBlockError` carries a human-readable error message indicating the
failure reason (e.g., "account is not blocked", "account group is not blocked",
"the reserved default account group is not a valid target"). Keep the identifier
passed to the method if you need to include it in a diagnostic.

```python
import openpit

engine = (
    openpit.Engine.builder()
    .no_sync()
    .builtin(openpit.pretrade.policies.build_order_validation())
    .build()
)
account_id = openpit.param.AccountId.from_int(1)
try:
    engine.accounts().replace_block_reason(account_id, "new reason")
except openpit.AccountBlockError as e:
    print(str(e))
```

### `AccountBlocked` reject code

When a pre-trade order is submitted for an account that is currently blocked
(directly or through its group), the engine rejects it with reject code
`RejectCode.ACCOUNT_BLOCKED`. This reject is returned through the normal
`StartResult.rejects` / `ExecuteResult.rejects` channel - it is not raised as an
exception.
