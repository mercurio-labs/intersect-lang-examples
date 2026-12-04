# FMEA language package

A small editable language for failure mode and effects analysis, built from the
Intersect Views harness template and moved here from Intersect Views on
2026-12-04. It owns its metamodel, grammar, Rcore validation and navigation,
view rules, notation and Rust source commands. Its only dependencies are the
pinned Model, Text and Views crates: the generic engine, host and client own the
shared mechanics. Its views use graph and grid forms.

The crate builds to a native library for its tests and to a WASM host for the
browser. `python -B tools/build_languages.py`, run from the repository root,
builds that host and assembles the language's folder at `dist/languages/fmea`:
the host, the starter project and its display text. [Language folders](../../web/languages/README.md)

In a connected Mercurio workspace, create the FMEA starter in **Models** and
open **FMEA Pump** in Workbench. Choose the `Failure analysis`, `Failure
worksheet`, or `Action register` view. To change a rating, focus a failure's RPN
label, press **F2**, and apply the validated edit. The source and worksheet
reflect the same change. Click **Save** to persist the source draft on the server.

The [Pump example](models/pump.fmea) contains an Analysis, an Item with its
function, two FailureModes with effect/cause/current control, three ratings,
and corrective Actions with description/owner/status/evidence.

- Ratings are Int32 values from 1 through 10. The graph's RPN label computes
  severity × occurrence × detection in Rcore. This follows the conventional
  RPN calculation described by [ASQ](https://asq.org/quality-resources/articles/failure-mode-and-effect-analysis-fmea?id=191be3dc32e1431a81bdd867614ab2f3).
  The language does not encode a standard-specific ranking handbook or Action
  Priority table. The sample's severity >= 8 color is an explicit view rule.
- Item function, failure mode/effect/cause/control, and action description cannot
  be empty. Sibling names must be unique. A done Action requires owner and evidence.
- Choose Failure worksheet for native QueryPlan projections of failure text and
  ratings, or Action register for descriptions/owners/status/evidence. The graph
  displays the computed RPN. Tables expose source bindings and copy/navigation;
  model edits use the graph's declared label commands.
- Select an RPN part and press F2, enter Severity/Occurrence/Detection and Apply.
  Select an Action status and press F2 to change Status (planned or done), Owner
  and Evidence. The host validates an isolated candidate before publication.
  Enter/double click reveals the exact declaration. Labels never drag nodes.
- Add items, failure modes and actions by editing the `.fmea` source.

Current scenes/rules use the qualified v5 contracts and Presentation v2. Definitions use
namespace `urn:intersect:fmea:1` and extension `.fmea`. No pack or external
semantic library is required. Cross-language models follow the separate
[decision record](https://github.com/mercurio-labs/intersect-views/blob/develop/docs/decisions/0001-cross-language-models.md).

Validation, from this directory:

```sh
python -B tools/compiler_build.py -- test --locked --offline
python -B tools/compiler_build.py -- clippy --all-targets --locked --offline -- -D warnings
python -B tools/compiler_build.py -- build --lib --locked --offline --release --target wasm32-unknown-unknown
```

The tests include the starter project as the language folder ships it. The
standalone page this language had in Intersect Views, and that page's browser
test, did not move: they were built on the Views test harness. The language is
seen through a Workbench.

Exact Model, Text and Views pins are in `Cargo.toml`. [Provenance](PROVENANCE.json)
records the template, adaptations and dependencies. These tests qualify this
language profile and example, not an organizational safety/rating process or a
standard conformance claim.
