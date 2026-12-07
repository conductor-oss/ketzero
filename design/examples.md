# Design: Twelve example programs (`examples/*.q4`, `qsim4/examples_registry.py`)

> **Implementation: Rust** (see `design/rust.md`). The behaviour below is binding; Python names (`qsim4.*`, argparse, `random.Random`) map to the Rust crates and names listed there. The Python package was deleted after parity was verified.

Implements seam S5 only. Uses `lang.parse`/`lang.run` and `QSimError`; never imports `core`.

## Files
- `examples/<name>.q4` x12; `qsim4/examples_registry.py`; `tests/examples/test_examples.py`
  (+ `tests/examples/__init__.py`).
- Header of every `.q4` (comment lines at top): `# <title>`, `# Problem: ...`, `# Expected: ...`
  (the same outcome table the registry holds, in words). One gate per line; a 1-qubit gate takes
  exactly one qubit, so "H on all" is one `H q` line per qubit.
- Bit order: outcome keys are `RunResult.counts` keys: `c3c2c1c0` if the file has MEASURE/RESET/IF,
  else `q3q2q1q0`. Unused qubits/cbits are 0, so keys start with 0s.

## Registry
- `path = Path(__file__).resolve().parent.parent / "examples" / f"{name}.q4"`, absolute string.
- `_EXAMPLES` is a literal tuple in the order of the table below. `expect` dicts are literals
  (uniform ones via comprehension), hand-derived, NOT computed by running the simulator.
  Import-time `assert abs(sum(expect.values()) - 1) < 1e-9` for each.
- `check_example(ex)`: read file, `parse(text, ex.path)`, `run(prog, ex.shots, ex.seed)`; catch
  `QSimError` -> `(False, str(e))`. Compare over the UNION of `expect` and observed keys:
  `abs(count/shots - expect.get(k, 0.0)) <= tolerance + 1e-12`. This also covers the seam's
  "tolerance == 0" rule. Message on failure: worst 3 keys as `key: expected X, got Y`; on success
  `"ok: N outcomes, max deviation D"`.
- `get_example(name)`: unknown -> `QSimError("E_EXAMPLE", f"unknown example '{name}'", "choose one of: <names>")`.

## The twelve (name: circuit, expected). Deterministic = tolerance 0.0, shots 1000.
Statistical ones: shots 4000, tolerance 0.04 (>=5 sigma at p=0.5). Seeds: 1..12 in table order.

1. `bell` (sampled, no MEASURE): `H 0; CX 0 1`. `0000`:.5, `0011`:.5. stat.
2. `ghz4` (sampled): `H 0; CX 0 1; CX 1 2; CX 2 3`. `0000`:.5, `1111`:.5. stat.
3. `qrng` (MEASURE ALL): `H` on 0..3. all 16 keys 1/16. stat.
4. `superdense`: Alice owns q0, Bob q1. `H 0; CX 0 1`; message m1m0=11: `X 0` (m1) then `Z 0` (m0);
   decode `CX 0 1; H 0; MEASURE 0 -> 0; MEASURE 1 -> 1`. c0 = Z-bit, c1 = X-bit.
   `0011`:1. det. (Header explains how to change the message: drop X and/or Z.)
5. `teleport` (IF): message `RY 0 pi/3` (P(1)=sin^2(pi/6)=0.25). `H 1; CX 1 2; CX 0 1; H 0;
   MEASURE 0 -> 0; MEASURE 1 -> 1; IF 1 == 1 X 2; IF 0 == 1 Z 2;` then un-prepare `RY 2 -pi/3`
   and `MEASURE 2 -> 2`. If teleport worked q2 is always 0 (any wrong correction/phase leaves
   P(c2=1)>0). `0000,0001,0010,0011`: .25 each. stat. Order X-then-Z matters.
6. `deutsch-jozsa`: inputs q0..q2, ancilla q3. `X 3; H 0..3;` oracle for balanced
   f(x)=x2 XOR (x0 AND x1): `CX 2 3; CCX 0 1 3`; `H 0..2`; `MEASURE 0..2 -> 0..2`.
   Phase kickback gives amplitude magnitude 1/2 on s2=1, any (s1,s0): `0100,0101,0110,0111`: .25
   each; `000` impossible (that is the "balanced" verdict). stat. Header shows that replacing the
   oracle by nothing (constant f=0) yields `0000`.
7. `bernstein-vazirani`: secret s=101 (s2 s1 s0). `X 3; H 0..3; CX 0 3; CX 2 3; H 0..2;
   MEASURE 0..2`. `0101`:1. det.
8. `grover2`: marked |q1q0=10>. `H 0; H 1;` one iteration: oracle `X 0; CZ 0 1; X 0`; diffusion
   `H 0;H 1;X 0;X 1;CZ 0 1;X 0;X 1;H 0;H 1`; `MEASURE 0 -> 0; MEASURE 1 -> 1`. N=4, one iteration
   is exact (sin 3*30deg = 1). `0010`:1. det.
9. `grover3`: marked 101. `H 0..2`; two iterations of: oracle `X 1; CCZ 0 1 2; X 1`; diffusion
   `H 0..2; X 0..2; CCZ 0 1 2; X 0..2; H 0..2`; `MEASURE ALL`. P(marked)=sin^2(5*asin(1/sqrt8))
   =121/128=0.9453125; each of the 7 others 1/128=0.0078125. Keys `0000..0111`. stat.
10. `qft4`: prep k=5 (`X 0; X 2`). QFT (qubit j ends with phase e^{2 pi i k 2^j/16}):
    `H 3; CP 2 3 pi/2; CP 1 3 pi/4; CP 0 3 pi/8; H 2; CP 1 2 pi/2; CP 0 2 pi/4; H 1; CP 0 1 pi/2;
    H 0; SWAP 0 3; SWAP 1 2`. Draper add a=3 in Fourier space: `P 0 3*pi/8; P 1 3*pi/4;
    P 2 3*pi/2; P 3 3*pi` (P on q_j = pi*a*2^j/8). Inverse QFT = exact reverse with negated
    angles: `SWAP 1 2; SWAP 0 3; H 0; CP 0 1 -pi/2; H 1; CP 0 2 -pi/4; CP 1 2 -pi/2; H 2;
    CP 0 3 -pi/8; CP 1 3 -pi/4; CP 2 3 -pi/2; H 3`. `MEASURE ALL`. 5+3=8: `1000`:1. det.
    (Header also says: with the add block removed it is the identity round trip, `0101`.)
11. `phase-estimation`: U=T, eigenstate |1> on q3 (`X 3`), eigenphase 1/8, 3 counting qubits
    q0..q2: `H 0;H 1;H 2; CP 0 3 pi/4; CP 1 3 pi/2; CP 2 3 pi;` inverse QFT3:
    `SWAP 0 2; H 0; CP 0 1 -pi/2; H 1; CP 0 2 -pi/4; CP 1 2 -pi/2; H 2`; `MEASURE 0..2 -> 0..2`.
    m=8*phi=1: `0001`:1. det. (Header: phi = m/8.)
12. `full-adder` (sampled): a=q0, b=q1, cin=q2, cout=q3 (starts 0); `H 0; H 1; H 2` (all 8 inputs);
    `CCX 0 1 3; CX 0 1; CCX 1 2 3; CX 1 2; CX 0 1` -> q2 = sum, q3 = cout, q0/q1 restored.
    Key = `cout sum b a`; truth table, each 1/8: `0000,0101,0110,1011,0100,1001,1010,1111`
    (inputs abc=000,100,010,110,001,101,011,111 in that order). stat.

Name slugs as written (`deutsch-jozsa`, `bernstein-vazirani`, `phase-estimation`, `full-adder`);
titles are free text; `problem` is the header's `Problem:` paragraph.

## Tests (`tests/examples/test_examples.py`, unittest)
list has 12 unique names in the order above; each file exists, starts with `#` header containing
`Problem:` and `Expected:`, parses; every expect sums to 1; `check_example` passes for all 12;
unknown name -> `E_EXAMPLE` with non-empty hint; failure/recovery: a dataclass copy
(`dataclasses.replace`) with a wrong `expect` returns `(False, msg)` naming the key, then the real
example returns `(True, _)`; a temp `.q4` with `H 4` returns `(False, ...)` mentioning `E_QUBIT_RANGE`.

## Dependencies on others (as written in the seams)
`lang.parse` must accept unary minus in params (`-pi/2`, `-pi/3`), `P 0 3*pi/8`, `CP`, `CCZ`,
`MEASURE ALL`, `IF c == v GATE`.
