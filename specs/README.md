# TLA+ model of qsim4's semantic core (`QSim4.tla`)

Files (owner: design-spec): `QSim4.tla`, `QSim4.cfg`, `abstraction.json` (adapter mapping),
this note. The model is the source of truth for the REPL `Machine` of seam S3: the 4-qubit
state plus 4 classical bits, changed one statement at a time by `lang.step`.

## What is modelled
- **State, exactly.** The model's gate set (`I X Z H CX CZ SWAP CCX`, all real) keeps every
  amplitude equal to `(pos[i] - neg[i]) / sqrt(2)^k` with natural numbers. Canonical form:
  `pos[i]`/`neg[i]` never both non-zero; never `k >= 2` with every numerator even (`Halve`);
  first non-zero amplitude positive (global sign is unobservable). Canonical form = the
  smallest `k` that makes all numerators integers, which is how the adapter reads the
  float state back. Phase gates (S, T, RX, U ...) are left to the acceptance checks.
- **Qubit numbering.** Basis index `i = sum(b_q * 2^q)`; sequence position `i+1`.
- **Gates** (`Gate`): validation precedence fixed here: `E_UNKNOWN_GATE` > `E_ARITY` >
  `E_QUBIT_RANGE` > `E_DUP_QUBIT`. Controls lead, target last; SWAP swaps the two.
- **Measurement** (`Measure(q, c, o)`): the outcome `o` is a parameter; it is allowed only
  with non-zero probability. The state is projected on `q = o` and renormalised exactly; `o` is
  written to `cbits[c+1]`. `E_CBIT_RANGE` is checked before `E_QUBIT_RANGE`.
- **Reset** (`Reset(q, o)`): measure with outcome `o`, then X if `o = 1`; cbits untouched.
- **IF** (`IfGate`): the gate is validated even when the condition is false (errors never
  depend on runtime cbits); the gate is applied only when `cbits[c+1] = v`.
- **Failure and recovery**: every error leaves state and cbits unchanged (ghost `atomicOk`);
  the next valid statement continues from the same machine.

## Invariants -> mutant that breaks it
| Invariant | Mutant Next | Fault |
|---|---|---|
| TypeOK | NextBadValue | MEASURE stores o+1 |
| Normalized (sum of squares = 2^k) | NextNoScale | H forgets 1/sqrt2 |
| Canonical | NextNoHalve | H result not reduced |
| IdleQubitsStayZero (qubits outside `Qubits` stay 0) | NextBigEndian | H indexes qubit 3-q |
| IdleCbitsStayZero | NextWrongCbit | MEASURE writes cbit c+1 |
| ErrorsAreAtomic | NextDirtyFail | `CX q q` flips q, then fails |
| MeasurementCollapses | NextNoCollapse | MEASURE keeps the superposition |

## Bounds
`Qubits = {0,1}`, `CBits = {0}`, `Gate1 = {H,Z}`, `Gate2 = {CX}`, `IfGates = {X}`, one bad
qubit (4), one bad cbit (4), one unknown gate (`FOO`). Reachable states are the real
2-qubit stabilizer states (up to sign) times 2 cbit values times 6 results: a few hundred
states, a few thousand transitions. Measurement is enabled only when the projected norm is
a power of two, true for every state reachable with these bounds.

## Conformance
The adapter (`specs/conformance/adapter.mjs`, written from `abstraction.json`) drives
`lang.parse_line` + `lang.step` on one `Machine`. It forces measurement outcomes by trying
seeds on deep copies, so no change to the seams is needed. The core needs no special rng
convention.
