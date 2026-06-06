# praxsim

A praxeology-consistent agent-based society simulator (Rust CLI). It starts from the
Crusoe model — one acting man, scarce means, ordinal wants, labor/leisure, saving, and
capital formation — and grows from there. The full theory and roadmap live in the parent
directory's `plan.md`; this repository is the executable kernel.

## Milestones

- M0 is the Crusoe/autarky kernel: one agent, ordinal value scales, labor/leisure
  choice, saving, capital formation, project completion, project abandonment, and
  physical capital consumption.
- M1 adds a designated-gold spot market society: multiple agents, per-good order
  books for non-money goods, ordinal reservation bids/asks, adaptive posting
  beliefs, market records, and trade tape output.
- M2 adds sound-money intertemporal exchange and capital structure: present
  gold for future gold loans, debt settlement by transfer of existing gold,
  ordinal agio schedules, labor hiring, timed capitalist projects, project sale
  proceeds, and read-only rate/structure metrics.
- M2.5 adds ordinal project-bundle appraisal: a cash-poor entrepreneur borrows
  real commodity credit to fund a roundabout project it values — appraised by an
  ordinal borrow/build/sell/repay counterfactual, never a scalar present-value —
  reserves that gold for the chosen project, sells real output, and settles the
  project debt. Still sound commodity money (banks/fiat begin in M3).
- M3 adds ledger-tracked money composition: public specie, bank demand claims,
  fiat, reserves, time deposits, TMS, commodity credit vs circulation credit,
  banks and fiduciary media, an issuer and fiat base, named first-receiver
  Cantillon routing, a sound/fractional/suspended/fiat regime ladder, a
  credit-disabled shadow counterfactual, and ABCT boom/bust records.
- M4 adds a read-only quantitative instrument for M3: distribution, price, labor,
  money-audit, bank-audit, and parameter-sweep reports. These measurements never
  feed back into agent decisions.
- M5 adds a barter-to-commodity-money V2 milestone: agents start with no
  designated money, trade goods for goods, derive saleability only from realized
  barter acceptance, promote SALT to commodity money, and then trade other goods
  against the emerged salt money. This is the non-gold control.
- M6 adds the physical-gold emergence control: gold starts as ordinary stock,
  participates in barter like FOOD, WOOD, SALT, CLOTH, and ORE, wins saleability,
  and is promoted into the existing gold money-balance representation. This is a
  sound-gold emergence control, not a fiat displacement claim.
- M7 bridges emerged gold into M3: the ledger starts from the exact M6
  gold-promotion endowment, then a separate fiat-displacement scenario applies a
  tick-0 fiscal fiat event. Ordinary payments spend fiat before specie, so first
  receivers retain emerged gold while fiat circulates.

## V2 scenario

| Scenario | Description | Example |
| --- | --- | --- |
| `menger-salt-money` | Non-gold control where salt becomes commodity money through realized saleability. | `cargo run -p praxsim -- run menger-salt-money -f table` |
| `menger-gold-money` | Physical-gold control where gold starts as stock and emerges as commodity money. | `cargo run -p praxsim -- run menger-gold-money -f table` |

V2 reports include the barter phase, the promotion tick, the emerged money good,
post-promotion spot trades, live quote counts, and the conserved money-unit total.
In `menger-gold-money`, all 16 gold units are physical `stock[GOLD]` before
promotion; every `Agent.gold` money balance is zero and records show
`money_good = None` with `total_money_units = 0`. At tick 3, gold promotes once:
the 16 stock units move into `Agent.gold`, `GOLD` leaves the traded-good books,
and later spot trades are WOOD, CLOTH, or ORE priced in gold. Gold's promotion
snapshot is 9 acceptances, 5000 bps share, 6 acceptor agents, and 4 counterpart
goods; the runner-up is FOOD with 4 acceptances, 2222 bps share, 2 acceptor
agents, and 1 counterpart good. The V2 tapes expose realized barter swaps,
saleability snapshots, and post-money spot trades:

```bash
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
```

## M3 scenarios

M3 table output includes money composition, bank/fiat credit, project cycle
counts, capital consumption, Cantillon deltas, and the shadow rate gap.

| Scenario | Description | Example |
| --- | --- | --- |
| `commodity-credit-neutral` | Sound-gold commodity credit without fiduciary or fiat expansion. | `cargo run -p praxsim -- run commodity-credit-neutral -f table` |
| `fractional-reserve` | Convertible bank demand-claim credit that opens a shadow loan-rate gap. | `cargo run -p praxsim -- run fractional-reserve -f table` |
| `suspension-of-convertibility` | Fractional banking followed by suspended redemption and wider credit. | `cargo run -p praxsim -- run suspension-of-convertibility -f table` |
| `fiat-credit-expansion` | Fiat credit boom, stop, abandonment, and capital consumption. | `cargo run -p praxsim -- run fiat-credit-expansion -f table` |
| `fiat-fiscal-cantillon` | Fiat fiscal issuance routed to named first receivers without forced credit bust. | `cargo run -p praxsim -- run fiat-fiscal-cantillon -f table` |
| `cantillon-isolation` | Narrow first-receiver fiat injection and realized wealth redistribution. | `cargo run -p praxsim -- run cantillon-isolation -f table` |
| `emerged-gold-sound-control` | M3 sound-gold ledger bridge from the M6 emerged-gold endowment. | `cargo run -p praxsim -- run emerged-gold-sound-control -f table` |
| `emerged-gold-fiat-displacement` | Tick-0 fiscal fiat routed to first receivers and spent before emerged-gold specie. | `cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table` |

### Emerged-gold M3 bridge

M6 selected gold through realized barter saleability and promoted 16 physical
gold units into `Agent.gold`. M7 starts M3 from that promoted endowment: all
16 units enter the public-specie ledger, `stock[GOLD]` is zero, and no bank
claims or fiat exist at construction.

The fiat-displacement scenario starts from the same sound-gold bridge state,
then applies three tick-0 events: switch the regime to fiat, enable fiscal
issuance, and print 8 fiat units to agents 7 and 8. The existing ledger payment
order spends fiat before demand claims before specie, so their first purchases
pay out fiat while their public specie remains 4 each. This is a narrow
fiat-first displacement control against emerged gold; it is not fractional
banking, an ABCT replay from emergent money, or a legal-tender, redemption, or
confiscation model.

```bash
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
```

## Commands

```bash
cargo test
cargo run -p praxsim -- run crusoe-capital
cargo run -p praxsim -- run crusoe-abandon -f csv
cargo run -p praxsim -- run market-barterish-gold -f table
cargo run -p praxsim -- run market-price-discovery --tape
cargo run -p praxsim -- run market-no-mutual-benefit -f csv
cargo run -p praxsim -- run time-market-basic -f table
cargo run -p praxsim -- run roundabout-capital -f table
cargo run -p praxsim -- run sound-money-100pct -f table
cargo run -p praxsim -- run sound-money-100pct --loan-tape
cargo run -p praxsim -- run sound-money-100pct --labor-tape
cargo run -p praxsim -- run sound-money-100pct --spot-tape
cargo run -p praxsim -- run borrow-to-build -f table
cargo run -p praxsim -- run borrow-to-build --loan-tape
cargo run -p praxsim -- run commodity-credit-neutral -f table
cargo run -p praxsim -- run fractional-reserve -f table
cargo run -p praxsim -- run fractional-reserve --bank-tape
cargo run -p praxsim -- run suspension-of-convertibility -f table
cargo run -p praxsim -- run fiat-credit-expansion -f table
cargo run -p praxsim -- run fiat-credit-expansion --money-tape
cargo run -p praxsim -- run fiat-fiscal-cantillon -f table
cargo run -p praxsim -- run cantillon-isolation -f table
cargo run -p praxsim -- run emerged-gold-sound-control -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- run emerged-gold-fiat-displacement --money-tape
cargo run -p praxsim -- run emerged-gold-fiat-displacement --spot-tape
cargo run -p praxsim -- run menger-salt-money -f table
cargo run -p praxsim -- run menger-salt-money -f csv
cargo run -p praxsim -- run menger-salt-money --barter-tape
cargo run -p praxsim -- run menger-salt-money --saleability-tape
cargo run -p praxsim -- run menger-salt-money --spot-tape
cargo run -p praxsim -- run menger-gold-money -f table
cargo run -p praxsim -- run menger-gold-money -f csv
cargo run -p praxsim -- run menger-gold-money --barter-tape
cargo run -p praxsim -- run menger-gold-money --saleability-tape
cargo run -p praxsim -- run menger-gold-money --spot-tape
cargo run -p praxsim -- metrics emerged-gold-fiat-displacement -f table
cargo run -p praxsim -- metrics fiat-credit-expansion -f table
cargo run -p praxsim -- metrics fiat-fiscal-cantillon -f csv
cargo run -p praxsim -- sweep fiat-credit-expansion --vary issuer-credit-per-tick=0,1,2,3 -f csv
```

Sweep keys are `issuer-credit-per-tick`, `bank-credit-per-tick`,
`reserve-ratio-bps`, and `fiscal-print`.
