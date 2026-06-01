# praxsim

A praxeology-consistent agent-based society simulator (Rust CLI). It starts from the
Crusoe model — one acting man, scarce means, ordinal wants, labor/leisure, saving, and
capital formation — and grows from there. The full theory and roadmap live in the parent
directory's `plan.md`; this repository is the executable kernel.

## M0 scope

This milestone is the Crusoe/autarky kernel only: one agent, ordinal value scales,
labor/leisure choice, saving, capital formation, project completion, project abandonment,
and physical capital consumption. No markets, no prices, no money. The M0 implementation
spec is `impl-01.md` (kept in the parent directory).

## Commands

```bash
cargo test
cargo run -p praxsim -- run crusoe-capital
cargo run -p praxsim -- run crusoe-abandon -f csv
```
