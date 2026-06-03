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
```
