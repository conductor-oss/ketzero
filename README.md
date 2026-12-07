# KetZero

![KetZero](guide/assets/logo.svg)

**|0⟩ KetZero**

KetZero is a Rust (no dependencies; see `design/rust.md`) state-vector simulator for 4 qubits and 4 classical bits, driven by a
small assembly language (`.q4` files), with a CLI, a REPL and 12 example programs. A TLA+ model of
the machine lives in `specs/QSim4.tla`.

## Build

```
cargo build --release                          # binary: target/release/ketzero
cargo install --path crates/qsim4-cli         # puts `ketzero` and the `qsim4` alias on PATH
cargo run --release -q -p qsim4-cli -- examples check   # no-install form
```

## Quick start (commands assume `ketzero` is on PATH)

```
$ ketzero examples run bell --seed 1
Bell state
Entangle two qubits into (|00>+|11>)/sqrt2.

shots: 4000  outcomes: final-state sample q3q2q1q0
  0000  1973   49.3%  #######################################
  0011  2027   50.7%  ########################################
```

`qsim4` is kept as an alias: `qsim4 run`, `qsim4 repl` and `qsim4 examples check` still work and behave the same.

Run your own file: `ketzero run prog.q4 [--shots N] [--seed S] [--state] [--json]`.
Qubit 0 is the least significant bit; bitstrings print as `q3q2q1q0` / `c3c2c1c0`.

## Language cheat-sheet

```
H 0 | CX 0 1 | RZ 2 pi/4 | CCX 0 1 3 | U 0 pi/2 0 pi   gate, qubits, then params
MEASURE 0 -> 1        measure qubit 0 into classical bit 1
MEASURE ALL           qubit i -> cbit i
RESET 2               BARRIER (no-op)
IF 0 == 1 X 3         conditional gate (cbit == 0|1)
# comment             params: numbers, pi, + - * / and parentheses
```
Gates: I X Y Z H S SDG T TDG SX RX RY RZ P U CX CY CZ CH SWAP CP CRZ CCX CSWAP CCZ.

## The 12 examples

`ketzero examples list` (name, default shots, title):

| name | shots | title |
|---|---|---|
| bell | 4000 | Bell state |
| ghz4 | 4000 | 4-qubit GHZ state |
| qrng | 4000 | Quantum random number generator |
| superdense | 1000 | Superdense coding |
| teleport | 4000 | Quantum teleportation |
| deutsch-jozsa | 4000 | Deutsch-Jozsa |
| bernstein-vazirani | 1000 | Bernstein-Vazirani |
| grover2 | 1000 | Grover search, 2 qubits |
| grover3 | 4000 | Grover search, 3 qubits |
| qft4 | 1000 | QFT addition |
| phase-estimation | 1000 | Quantum phase estimation |
| full-adder | 4000 | Reversible full adder |

`ketzero examples check` runs all 12 against their expected results.

## Failure and recovery

1. A typo in a file (`bad.q4` has `H 0` then `FOO 1`):

```
$ ketzero run bad.q4
line 2, col 1: E_UNKNOWN_GATE: unknown gate 'FOO'
  hint: available gates: I X Y Z H S SDG T TDG SX RX RY RZ P U CX CY CZ CH SWAP CP CRZ CCX CSWAP CCZ
$ echo $?
2
```
Fix the line (e.g. `H 1`) and it runs:
```
$ ketzero run ok.q4 --shots 8 --seed 1
shots: 8  outcomes: final-state sample q3q2q1q0
  0000  1   12.5%  #############
  0001  3   37.5%  ########################################
  0010  1   12.5%  #############
  0011  3   37.5%  ########################################
```

2. In the REPL a bad line is reported and the machine is untouched:

```
$ printf 'H 0\nCX 0 1\nCX 0 7\n:state\nMEASURE ALL\n' | ketzero repl --seed 1
line 3, col 6: E_QUBIT_RANGE: qubit 7 is out of range
  hint: qubits are numbered 0 to 3
|0000>  +0.707107+0.000000i  p=0.500000
|0011>  +0.707107+0.000000i  p=0.500000
classical: c3c2c1c0 = 0000
c3c2c1c0 = 0011
```
(the error goes to stderr, the rest to stdout). REPL meta commands: `:state :probs :reset :load FILE :help :quit`.

## Guide

An illustrated guide to how quantum computers work, a walkthrough of the 12 examples with animations,
and a tutorial on writing `.q4` programs: start at [guide/index.html](guide/index.html) or go straight to
[guide/writing-programs.html](guide/writing-programs.html). The guide opens directly in a browser
(no server, no build step). To regenerate the animation traces after changing a program:
`cargo run --release -q -p qsim4-guide` (`-- --check` verifies they are up to date).

The guide is published to GitHub Pages at <https://conductor-oss.github.io/ketzero/> by
`.github/workflows/pages.yml` on every push to `main` that touches `guide/`, `examples/` or `crates/`
(the workflow fails if the traces are stale). One-time setup: in the repository's
**Settings → Pages**, set **Source** to **GitHub Actions**.

## Tests

```
ketzero examples check
```

## TLA+ model

The mathematical definition of the machine is in `specs/` (`QSim4.tla`, `QSim4.cfg`, `README.md`).

---

Built by [Conductor Software Factory](https://github.com/conductor-oss/conductor-software-factory)
