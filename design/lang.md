# Design: `.q4` language and interpreter (`qsim4/lang/`)

> **Implementation: Rust** (see `design/rust.md`). The behaviour below is binding; Python names (`qsim4.*`, argparse, `random.Random`) map to the Rust crates and names listed there. The Python package was deleted after parity was verified.

Implements seam S3 exactly. This file only records what S3 leaves open. Imports allowed:
stdlib, `qsim4.errors` (S1), `qsim4.core` (S2: `GATES`, `apply_gate`, `measure`, `reset`,
`probabilities`, `sample`, `zero_state`). Never import `qsim4.cli` or `qsim4.examples_registry`.

## Modules
| file | contents |
|---|---|
| `__init__.py` | public S3 names only, re-exported **lazily** via PEP 562 `__getattr__` (name -> submodule), so any submodule imports cleanly while siblings are still being built |
| `model.py` | `Instruction`, `Program`, `Machine`, `RunResult`, `new_machine` (dataclasses as in S3) |
| `lexer.py` | `Token`, `tokenize(code: str, line: int) -> list[Token]` |
| `expr.py` | safe param evaluator over a token slice |
| `parser.py` | `parse`, `parse_line` |
| `interp.py` | `step`, `run` |

## Lexer
`parse_line` first cuts at the first `#`, then tokenizes the rest. `Token(kind, text, col,
space_before)`; `col` is 1-based in the **original** line (tabs count 1). Kinds: `INT` (digits
only), `NUM` (`1.5`, `.5`, `1e-3`), `WORD` (`[A-Za-z_]\w*`), `ARROW` (`->`, longest match wins
over `-`), `EQEQ`, `COMMA`, `LPAREN`, `RPAREN`, `OP` (`+ - * /`). Any other character is
`E_PARSE` at its column (hint: list what is allowed). `space_before` drives param splitting.

## Parser (`parse_line`)
Keyword/gate = first WORD, upper-cased. Dispatch: `MEASURE`, `RESET`, `BARRIER`, `IF`, else a
gate looked up in `core.GATES` (`E_UNKNOWN_GATE` at the word's col; hint offers
`difflib.get_close_matches` suggestion and the gate list).

- **Gate**: take exactly `spec.n_qubits` operands, separated by whitespace and/or commas.
  Fewer `INT` tokens available -> `E_ARITY` (col = first missing position, i.e. end of code + 1
  or the offending token). Non-integer qubit token (`H 1.5`, `H x`) -> `E_PARSE`. Signed
  (`H -1`) or `>3` -> `E_QUBIT_RANGE` at that token. Repeated qubit -> `E_DUP_QUBIT` at the
  second occurrence. Range is checked before duplicates, left to right. For a gate with no
  params, surplus integer operands (`H 0 1`, `CX 0 1 2`, `X 0 5`) are counted first and give
  `E_ARITY` (usage hint) before any range or duplicate check. One optional comma may separate
  the qubit list from the params.
- **Param splitting** (rest of line after qubits): split at top-level (paren depth 0) commas;
  additionally split at whitespace when the previous token ends an operand (`INT NUM WORD`
  `)`) and the next begins one (`INT NUM WORD (`) **or** is a `+`/`-` with `space_before` and
  *no* space after it (so `U 0 pi/2 0 -pi` is 3 params; `pi -1` is two params; `pi - 1` and
  `pi-1` are one). Operand immediately glued to operand (`2pi`) -> `E_PARSE`, hint
  "write 2*pi". Count != `spec.n_params` -> `E_ARITY`, hint is the usage string built from the
  spec, e.g. ``RZ takes 1 qubit and 1 parameter, e.g. `RZ 0 pi/2` ``; col = first surplus token
  or end of code. Each param chunk is evaluated by `expr`.
- **MEASURE**: `MEASURE ALL` -> one `Instruction(op="MEASURE", qubits=(0,1,2,3), cbit=None)`
  (qubit i -> cbit i). `MEASURE q -> c` -> `qubits=(q,), cbit=c`. Missing `->` or tokens after
  the cbit -> `E_PARSE`; bad q -> `E_QUBIT_RANGE`; bad c -> `E_CBIT_RANGE`.
- **RESET q**: qubit rules as above. **BARRIER**: no operands allowed (`E_PARSE` otherwise);
  parsed to `Instruction("BARRIER", ())`.
- **IF c == v GATE ...**: `c` must be `0..3` (`E_CBIT_RANGE`), `v` in `{0,1}` (`E_PARSE`, hint
  "v is 0 or 1"). The rest is parsed as a gate statement; `MEASURE`/`RESET`/`BARRIER`/`IF`
  after the condition -> `E_PARSE` ("IF only guards a gate"). Result: the gate Instruction
  with `cond=(c, v)`.
- Blank or comment-only -> `None`. `Instruction.line` = the `line` argument.
- Every `QSimError` carries `line` and `col`, and a non-empty actionable `hint`.

`parse(text, source)`: `text.splitlines()`, `parse_line(l, n)` for each (1-based `n`), collect
non-`None`. Raises the **first** error (no multi-error recovery). Empty program is valid.
`source` is stored on `Program` only; it is not injected into messages.

## Expression evaluator (`expr.py`)
Recursive descent, no `eval`/`ast.literal_eval`/`compile`:
`expr := term (('+'|'-') term)*`; `term := unary (('*'|'/') unary)*`;
`unary := ('+'|'-') unary | atom`; `atom := NUM | INT | pi | '(' expr ')'`. `pi` is
case-insensitive; no other identifiers, no `**`, no functions. Nesting depth cap 50.
Every failure is `E_PARAM` at the offending token: unknown identifier (hint "only `pi` is
defined"), unbalanced paren, empty expression, division by zero, overflow, or a non-finite
result (check `math.isfinite`). Returns `float`.

## Machine and `step` (`interp.py`)
`Machine(state, cbits)`; `cbits` is a 4-list. `step` computes the new `(state, cbits)` in locals
and commits only at the end (`m.state = ns; m.cbits[:] = nc`, preserving list identity), so a
`QSimError` from anywhere leaves `m` untouched. Validation happens before the RNG is used, so a
failed step consumes no randomness.
- `cond` set and `m.cbits[c] != v` -> no-op. `BARRIER` -> no-op.
- Gate -> `core.apply_gate(state, op, qubits, params)`; re-validates hand-built instructions.
- `RESET` -> `core.reset`. `MEASURE` with `cbit` -> `core.measure`, `cbits[cbit] = bit`.
  `MEASURE` with `cbit is None` -> measure qubits 0..3 in order, qubit i -> cbit i.

## `run`
1. `shots` must be an `int` (not `bool`) in `1..100000` else `E_SHOTS` (raised first, before any
   execution; hint "choose 1 to 100000").
2. `rng = random.Random(seed)`, one instance for the entire run.
3. **Static** program (no `MEASURE`, `RESET`, or `cond` anywhere): execute once from
   `|0000>`, `core.sample(final, shots, rng)`; `measured=False`; counts keyed `q3q2q1q0`.
4. **Dynamic** otherwise: per shot, fresh `Machine`, execute all instructions with `step`.
   - If the program contains a `MEASURE`: `measured=True`, count `"".join(map(str, reversed(cbits)))`
     (`c3c2c1c0`).
   - If it has `RESET`/`IF` but no `MEASURE`: `measured=False`; per shot draw one outcome with
     `core.sample(final, 1, rng)` and count the `q3q2q1q0` key.
   - **Prefix cache** (required for speed at 100k shots): run the leading instructions that are
     unconditional gates/BARRIER once; each shot starts from that state. Results must be
     identical to the naive loop for the same seed (gates never draw from the RNG).
5. `counts` is returned with keys sorted; `final_state` is the state after the last shot (the
   single final state for static); `probabilities = core.probabilities(final_state)`.
Same `(program, shots, seed)` -> identical `RunResult`.

## Tests (`tests/lang/`, stdlib unittest; needs `tests/lang/__init__.py`)
`test_lexer`, `test_expr`, `test_parser` (one case per error code with exact line/col and
non-empty hint; param splitting cases above), `test_step` (atomicity: bad instruction after a
good H leaves state/cbits unchanged; IF both branches), `test_run` (Bell counts only `00`/`11`
keys, seed determinism, `E_SHOTS` 0/100001/True, dynamic vs static keys, prefix cache equals
naive reference).
