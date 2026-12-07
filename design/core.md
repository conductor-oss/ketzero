# Design: core — state-vector engine (S1 + S2)

> **Implementation: Rust** (see `design/rust.md`). The behaviour below is binding; Python names (`qsim4.*`, argparse, `random.Random`) map to the Rust crates and names listed there. The Python package was deleted after parity was verified.

Builds exactly the S1/S2 signatures in `design/architecture.md`. This file lists only the
decisions the seams leave open.

## Layout and ownership
- `qsim4/errors.py` — `QSimError` only. Imports nothing from the package (no cycles).
  `__str__`: `"line L, col C: CODE: msg\n  hint: hint"`; with `line` set but `col` None use
  `"line L: CODE: ..."`; with `line` None omit the prefix. The constructor raises
  `ValueError` if `hint` is empty (programmer error), so every code path has a hint.
- `qsim4/core/gates.py` — `GateSpec`, `GATES`, matrix builders, `apply_gate`.
- `qsim4/core/state.py` — `zero_state`, `measure`, `reset`, `probabilities`, `sample`.
- `qsim4/core/__init__.py` — constants (`NUM_QUBITS`, `DIM`, `EPS`) and re-exports of the
  S2 names. Constants live in `qsim4/core/consts.py` so `gates.py`/`state.py` import them
  without importing the package `__init__` (no cycle).
- Tests: `tests/core/__init__.py` (empty), `test_gates.py`, `test_state.py`, `test_errors.py`.

## Gate table
Data-driven. Each gate is `(n_controls, n_targets, n_params, matrix_fn)`; `GateSpec` is
derived from it (`n_qubits = n_controls + n_targets`). `matrix_fn(*params)` returns a
tuple-of-tuples: 2x2 for one target, 4x4 for SWAP. Controlled gates reuse the base matrix:
`CX/CCX`→X, `CY`→Y, `CZ/CCZ`→Z, `CH`→H, `CP`→P, `CRZ`→RZ, `SWAP`→(0 controls, 2 targets),
`CSWAP`→(1 control, 2 targets, SWAP matrix). Controls are the leading qubits.

Exact matrices (Qiskit): `S=diag(1,i)`, `SDG=diag(1,-i)`, `T=diag(1,e^{iπ/4})`, `TDG` its
conjugate, `SX=½[[1+i,1-i],[1-i,1+i]]`, `RX=[[c,-is],[-is,c]]`, `RY=[[c,-s],[s,c]]` with
`c=cos(θ/2), s=sin(θ/2)`, `RZ=diag(e^{-iθ/2}, e^{iθ/2})` (NOT phase-corrected; CRZ inherits
this), `P(λ)=diag(1,e^{iλ})`, `U(θ,φ,λ)=[[c, -e^{iλ}s],[e^{iφ}s, e^{i(φ+λ)}c]]`.
Write `Z`, `S`, `SDG`, `X`, `Y` entries as exact literals (`-1`, `1j`), not via `exp`, so
`Z|1>` is exactly `-|1>`.

## apply_gate algorithm
One generic routine, no per-gate code:
1. Validate (order below). 2. `cmask` = OR of `1<<q` over controls; `out = list(state)`.
3. One target `t`: for each `k` with bit `t` clear and `(k & cmask) == cmask`, let
   `j = k | 1<<t`; `out[k] = m00*a[k]+m01*a[j]`, `out[j] = m10*a[k]+m11*a[j]`.
4. SWAP targets `(a,b)`: for each `k` with bit a set, bit b clear, controls satisfied: swap
   `out[k]` with `out[k ^ (1<<a) ^ (1<<b)]` (pure permutation, no arithmetic).
5. Return `tuple(out)`. Never mutates input. No renormalisation (gates are unitary; drift
   is ~1e-16/gate, far below EPS); no zeroing of tiny residues.

Validation order (first failure wins, all with `line=None`): name (case-insensitive,
`.upper()`) not in `GATES` → `E_UNKNOWN_GATE` (hint lists valid names); `len(qubits)` or
`len(params)` wrong → `E_ARITY` (message says expected vs got); any qubit not an `int`
(reject `bool`) or outside 0..3 → `E_QUBIT_RANGE`; duplicate qubit → `E_DUP_QUBIT`; any
param not `int|float` (reject `bool`) or non-finite → `E_PARAM`. A `state` whose length is
not 16 is a programmer error: raise `ValueError` (exit 1), not `QSimError`.

## Measurement, reset, probabilities, sampling
- `p1 = Σ|a_k|²` over `k` with bit q set; total `n = Σ|a_k|²`. Outcome is 1 iff
  `rng.random() * n < p1`. **Exactly one `rng.random()` call per measure/reset**, even when
  the outcome is certain, so RNG streams stay aligned across equivalent programs.
- Collapse: zero amplitudes inconsistent with the outcome, divide the survivors by
  `sqrt(p_outcome)` (p computed from `n`), so the result has norm 1 within EPS. Guard: if the
  chosen branch has probability < EPS² (possible only via rounding), take the other branch.
- `reset` = measure, then if outcome 1 flip qubit q by permuting amplitudes directly (an X;
  do not call `apply_gate`, so state.py does not depend on gates.py). One RNG call.
- `measure`/`reset` with qubit not an int in 0..3 → `E_QUBIT_RANGE`.
- `probabilities`: `|a_k|²` divided by their sum, so the tuple sums to 1 to float accuracy.
- `sample(state, shots, rng)`: build cumulative sums of `probabilities`, per shot draw
  `rng.random()` and `bisect_right(cum, r)`, clamp the index to 15; no state change.
  Result keys are `format(k, "04b")` (`q3q2q1q0`), only outcomes seen, sorted ascending.
  `shots < 0` → `ValueError`. (The `E_SHOTS` range check is lang's, not core's.)

## Invariants
Norm within `1 ± EPS` after every public function; `zero_state()` returns `(1+0j, 0j × 15)`
as a tuple of `complex`. Everything is stdlib (`cmath`, `math`, `bisect`, `random`).

## Tests (written by the build items)
Independent oracle: tests build the expected full 16×16 operator with their own Kronecker
product code from the matrix table and compare it to `apply_gate` on every basis state
(tolerance EPS) for every gate on several qubit placements (including non-adjacent and
reversed control order, e.g. `CX 3 0`, `CCX 3 1 0`). Also: unitarity/norm after each gate on
a random state, H·H=I, S²=Z, T⁴=Z, SX²=X, Bell/GHZ amplitudes, `U(π,0,π)=X` up to EPS, one
test per error code and per validation-order case, measure collapse + renormalise, same seed
⇒ same outcomes, 4000-shot sampling of `H` on one qubit within 5σ, `reset` leaves qubit at 0.
