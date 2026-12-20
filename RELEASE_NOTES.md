<!-- release-version: 0.13.0 -->

Adds a short limit to Spot Funds, so an account can sell an asset it does not
hold, down to a depth you set for that account and asset. The engine keeps the
proceeds of a short sale apart from available cash and returns them as the
position is bought back. Prices, quantities and money now keep their exact
value in every language, and input that would lose precision returns an error.

- Short limits in reject or review mode that can change while the engine runs.
- Short-sale proceeds with their cost basis in balance outcomes and account
  adjustments, so P&L includes the currency gain or loss on them.
- Fix for market buys by quantity that reserved less than their fill could
  cost. The check uses the ask when it is above the mark price plus slippage.
- Fix for P&L booked from an old entry price after an adjustment empties a
  position or turns it from long to short, or back.
- Fix for a quote read inside an engine call that could return the general
  quote in place of the account group's own.

### Breaking changes

- Execution reports carry `reserved_amount_before` in place of
  `remaining_reserved_quantity`. Pass the part of the order's reservation that
  was unused before this report, as a quantity or a volume to match the order.
- Money and quantity types no longer take or return binary floats. Pass decimal
  strings, exact decimals or integers, and use integers as arithmetic scalars.
- Go getters for sides, position effects, modes, leverage and order flags also
  return an error, and so do the direction, position size and amount helpers,
  the leverage constructors and `GetOptional`. Handle it at each call. The zero
  value of `optional.Bool` is now unset instead of false.
- Python custom policies must return an explicit result. Replace
  `PolicyDecision` with `PolicyPreTradeResult`, return an empty list instead
  of `None` when the start stage accepts an order, and `None` instead of `False`
  from `apply_execution_report`.
- Rust policies that build `AccountOutcomeEntry` themselves have a new field to
  set, `short_proceeds`.
- The settlement scheme API is removed from the reference book. It only stored
  those values, so keep them in your application.
- Market data builders drop `no_sync` where the engine already sets the mode.
  Remove the call, or choose full synchronization.
- Rebuild C and C++ consumers against the 0.13.0 headers and native runtime.
