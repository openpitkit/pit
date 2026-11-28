# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.


import time
import types
from datetime import timedelta

import openpit
import openpit.marketdata
import openpit.pretrade.policies
import pytest

# Mirrors public Python examples from:
# - https://wiki.openpit.dev/Market-Data/
# - https://wiki.openpit.dev/Market-Data-TTL/
# - https://wiki.openpit.dev/Market-Data-Pricing/
# If this file changes, update every linked documentation snippet.


@pytest.mark.integration
def test_example_wiki_market_data_register_push_get() -> None:
    # Source: https://wiki.openpit.dev/Market-Data/
    # - Pushing and Reading Quotes
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )

    aapl = openpit.Instrument("AAPL", "USD")
    aapl_id = service.register(aapl)

    # Publish a full snapshot into the default ("everyone-else") bucket.
    # Caller computes feed-observation-to-call age; the SDK cannot know it.
    quote_source_age = timedelta(milliseconds=20)
    service.push(
        aapl_id,
        openpit.marketdata.Quote(mark="150", bid="149.5", ask="150.5"),
        quote_source_age,
    )

    # Read for an account with no group: the lookup falls through to the
    # default bucket. account_info exposes .account_group returning
    # AccountGroupId | None. In policy code this is usually the pre-trade
    # context; here we use a simple stand-in.
    account_id = openpit.param.AccountId.from_int(1)
    account_info = types.SimpleNamespace(account_group=None)
    quote = service.get(
        aapl_id,
        account_id,
        account_info,
        openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
    )
    assert quote.mark == openpit.param.Price("150")
    assert quote.bid == openpit.param.Price("149.5")

    # resolve recovers the id from the instrument name.
    assert service.resolve(aapl) == aapl_id


@pytest.mark.integration
def test_example_wiki_market_data_replace_vs_patch() -> None:
    # Source: https://wiki.openpit.dev/Market-Data/ - Replace Versus Patch
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    aapl_id = service.register(openpit.Instrument("AAPL", "USD"))

    service.push(
        aapl_id,
        openpit.marketdata.Quote(mark="100", bid="99", ask="101"),
        timedelta(),
    )

    # A mark-only observation clears bid and ask.
    service.push(aapl_id, openpit.marketdata.Quote(mark="105"), timedelta())

    account_id = openpit.param.AccountId.from_int(1)
    account_info = types.SimpleNamespace(account_group=None)
    quote = service.get(
        aapl_id,
        account_id,
        account_info,
        openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
    )
    assert quote.mark == openpit.param.Price("105")
    assert quote.bid is None
    assert quote.ask is None


@pytest.mark.integration
def test_example_wiki_market_data_finite_ttl_hides_stale_quote() -> None:
    # Source: https://wiki.openpit.dev/Market-Data-TTL/ - Quote Freshness
    # A 50 ms service-wide lifetime: quotes older than that read as absent.
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.within(timedelta(milliseconds=50)))
        .build()
    )
    aapl_id = service.register(openpit.Instrument("AAPL", "USD"))

    account_id = openpit.param.AccountId.from_int(1)
    account_info = types.SimpleNamespace(account_group=None)

    def read():
        return service.get_optional(
            aapl_id,
            account_id,
            account_info,
            openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
        )

    service.push(aapl_id, openpit.marketdata.Quote(mark="200"), timedelta())
    assert read() is not None

    # After the lifetime elapses the quote reads as absent.
    time.sleep(0.08)
    assert read() is None

    # A fresh push restores visibility.
    service.push(aapl_id, openpit.marketdata.Quote(mark="205"), timedelta())
    assert read() is not None


@pytest.mark.integration
def test_example_wiki_market_data_clear_then_recover() -> None:
    # Source: https://wiki.openpit.dev/Market-Data/ - Clearing a Quote
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    aapl_id = service.register(openpit.Instrument("AAPL", "USD"))

    account_id = openpit.param.AccountId.from_int(1)
    account_info = types.SimpleNamespace(account_group=None)

    service.push(aapl_id, openpit.marketdata.Quote(mark="200"), timedelta())

    # clear hides the quote but keeps the instrument registered.
    service.clear(aapl_id)
    assert (
        service.get_optional(
            aapl_id,
            account_id,
            account_info,
            openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
        )
        is None
    )

    # Pushing again restores a quote for the same id.
    service.push(aapl_id, openpit.marketdata.Quote(mark="210"), timedelta())
    assert (
        service.get_optional(
            aapl_id,
            account_id,
            account_info,
            openpit.marketdata.QuoteResolution.ACCOUNT_THEN_GROUP_THEN_DEFAULT,
        )
        is not None
    )


@pytest.mark.integration
def test_example_wiki_market_data_market_orders_book_top_override() -> None:
    # Source: https://wiki.openpit.dev/Market-Data-Pricing/
    # - Pricing Market Orders → Python
    builder = openpit.Engine.builder().no_sync()

    # A shared market-data service feeds the policy's market-order pricing.
    market_data = builder.market_data(openpit.marketdata.QuoteTtl.infinite()).build()
    aapl = openpit.Instrument("AAPL", "USD")
    aapl_id = market_data.register(aapl)
    market_data.push(
        aapl_id,
        openpit.marketdata.Quote(mark="200", bid="199.5", ask="200.5"),
        timedelta(),
    )

    # Price market orders from the top of book (ask for buys, bid for sells).
    # The global slippage is 100 bps, but AAPL overrides it to zero, so a buy
    # is priced exactly at the ask.
    engine = builder.builtin(
        openpit.pretrade.policies.build_spot_funds().market_data(
            market_data,
            global_slippage_bps=100,
            pricing_source=openpit.pretrade.policies.SpotFundsPricingSource.BOOK_TOP,
            overrides=[
                openpit.pretrade.policies.SpotFundsOverrideEntry(
                    target=(
                        openpit.pretrade.policies.SpotFundsOverrideTargetInstrument(
                            instrument=aapl_id
                        )
                    ),
                    override=openpit.pretrade.policies.SpotFundsOverride(
                        slippage_bps=0
                    ),
                )
            ],
        )
    ).build()

    account_id = openpit.param.AccountId.from_int(99224416)
    seed = openpit.AccountAdjustment(
        operation=openpit.AccountAdjustmentBalanceOperation(asset="USD"),
        amount=openpit.AccountAdjustmentAmount(
            balance=openpit.param.AdjustmentAmount.absolute(
                openpit.param.PositionSize(1000)
            )
        ),
    )
    engine.apply_account_adjustment(account_id=account_id, adjustments=[seed])

    def market_buy() -> openpit.Order:
        return openpit.Order(
            operation=openpit.OrderOperation(
                instrument=aapl,
                account_id=account_id,
                side=openpit.param.Side.BUY,
                trade_amount=openpit.param.TradeAmount.quantity("1"),
                price=None,
            ),
        )

    # Market buy (no price): priced at the ask 200.5 because the override pins
    # slippage to zero. The seeded balance covers it, so it passes.
    passed = engine.execute_pre_trade(order=market_buy())
    assert passed.ok
    passed.reservation.commit()

    # A full replace that carries only the mark drops bid and ask. With the
    # BookTop source there is no ask to price a buy, so it is rejected.
    market_data.push(
        aapl_id,
        openpit.marketdata.Quote(mark="215"),
        timedelta(),
    )
    rejected = engine.execute_pre_trade(order=market_buy())
    assert not rejected.ok
    assert (
        rejected.rejects[0].code == openpit.pretrade.RejectCode.MARK_PRICE_UNAVAILABLE
    )

    # Harness: with the book top restored, the market buy must lock the ask.
    market_data.push(
        aapl_id,
        openpit.marketdata.Quote(mark="200", bid="199.5", ask="200.5"),
        timedelta(),
    )
    priced = engine.execute_pre_trade(order=market_buy())
    assert priced.ok
    assert [price for _, price in priced.reservation.lock.entries()] == [
        openpit.param.Price("200.5")
    ]
    priced.reservation.rollback()


@pytest.mark.integration
def test_example_wiki_market_data_push_for_fan_out() -> None:
    # Source: https://wiki.openpit.dev/Market-Data/
    # - Targeted Fan-Out: push for
    service = (
        openpit.Engine.builder()
        .no_sync()
        .market_data(openpit.marketdata.QuoteTtl.infinite())
        .build()
    )
    aapl_id = service.register(openpit.Instrument("AAPL", "USD"))

    group_id = openpit.param.AccountGroupId.from_int(7)

    # Fan out to two accounts and one group simultaneously.
    service.push_for(
        aapl_id,
        openpit.marketdata.Quote(mark="150"),
        timedelta(),
        [
            openpit.param.AccountId.from_int(10),
            openpit.param.AccountId.from_int(11),
        ],
        [group_id],
    )

    # Read back for account 10 under AccountOnly - hits the per-account bucket.
    account_info = types.SimpleNamespace(account_group=None)
    quote = service.get(
        aapl_id,
        openpit.param.AccountId.from_int(10),
        account_info,
        openpit.marketdata.QuoteResolution.ACCOUNT_ONLY,
    )
    assert quote.mark == openpit.param.Price("150")
