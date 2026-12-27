# AC by formula (electrical model stage 5, level 4)

Spec: `docs/superpowers/specs/2026-12-25-electrical-model-design.md`.

## Shape

- New module `madake-base/src/ac_calc.rs`. It computes on the merged project sheet, without a solver and
  without a new file field. It post-processes `VerifyReport` and `SimOpResult`. A project with no AC
  source is returned untouched, so DC results stay byte-identical.
- Graph: wire segments (split like the DC deck) and cable cores carry length and size; terminal
  pass-through, jumpers, fuses, breakers and contacts are zero-length edges. Sources, transformer
  secondaries are supplies; loads and transformer primaries are sinks.
- A path is used only when every edge on it is a graph bridge (no second path).

## Formulas (only those of the spec, plus the definition of AC power)

- Drop per conductor `K·L·I/(1000·A)`: 17.8 for each of the two conductors of a two-wire circuit
  (35.6 in total), 30.8 per phase conductor of a three-phase load. Percent of the circuit voltage.
- Line to neutral of a three-phase source: V / sqrt(3) (balanced).
- Current: entered or written rated current; else P / (V·pf) or P / (sqrt(3)·V·pf). No default pf,
  no efficiency: a motor with power only is not judged.
- Currents add arithmetically. Ampacity x reduction factor, fuse/breaker `rated_a`, contact `contact_a`.
- Transformer primary current: max(rated_va / primary_v, secondary current x V2 / V1).

## Not judged

No current/power/pf, motor with power only, unknown consumption (converter, rectifier, PLC, block),
no wire length or size, two paths, two poles, open contact, missing transformer data, voltage that
differs from the circuit, neutral shared by phases, unbalanced conductor of a three-phase load.
A supply with such a load never reports a rating as passed.

## Tasks

1. Open items: ac_source pin 2 follows entered data; coil `coil_v` without AC/DC mark reads the value;
   `madake potentials` shows 不一致.
2. `ac_calc` with hand-calculated tests (current, drop, ampacity, ratings, not-judged cases).
3. Wire into verify and simulation; locales; frontend band text for AC.
4. CLI, MCP and Link API wording; manual, test cases, feature inventory, spec "as built".
