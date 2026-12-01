# Intersect Modelica

An authored Rcore metamodel and local toolkit for Modelica 3.7 source. The package reads `.mo` files into typed, ordered model graphs, resolves declarations across supplied resources, runs source checks, and writes Modelica from the graph. The [coverage ledger](docs/coverage.md) maps the released specification to the schema, fixtures, and semantic checks.

## Run locally

Run these from this folder, which is a Cargo workspace of its own. Use Rust 1.88 or later. The manifest pins Intersect Model to the revision the rest of this repository uses; the toolkit uses its public Rcore compilation, checked model editing, and archive APIs. This package has a lockfile and does not require an installed Modelica compiler.

```sh
cargo test --locked --offline
cargo run --locked --offline -- check tests/fixtures/circuit
cargo run --locked --offline -- parse tests/fixtures/circuit/Bench/Loop.mo
cargo run --locked --offline -- emit tests/fixtures/circuit/Bench/Loop.mo
```

On a machine with an empty Cargo cache, run the first build with network access by omitting `--offline`. The CLI also supports `schema` to compile and print the [Rcore definition](language/modelica.rcore), `model PATH...` to write an Intersect archive to standard output, and `roundtrip PATH...` to check graph equivalence after emitting and reparsing. `check`, `model` and `roundtrip` accept files or recursively scanned directories. `check` prints declarations, bindings and diagnostics as JSON and exits unsuccessfully on diagnostics.

## Use the model API

`parse` reads one source resource and returns the typed graph, byte spans, and original source. `analyze` accepts a set of resources and reports source declaration bindings. Each binding records its authored path and a resolved, predefined, deferred, missing, or ambiguous result.

`compile_metamodel` and `to_intersect` load authored graphs into a checked Intersect model. `to_linked_intersect` also stores source-to-declaration references and deferred binding states in a separate analysis resource. The CLI archive includes that resource. Use Intersect's editing and archive APIs on that model. `from_intersect` reconstructs a resource's graph, and `write_modelica` emits it. Whole-file emission reparses the generated text and compares the graph while allowing source locations to change. Canonical output formats the authored structure. Use `Document::source` to recover the original whitespace and lexical comments.

The parser implements Appendix A's stored definitions, declarations, modifications, equations, statements, and expressions. The graph includes structured annotations, typed unit syntax, and a separate result-reference entry point. The source checks cover concrete rules such as duplicate declarations, end names, protected access, section and prefix restrictions, and control-statement placement. See the ledger for the status of type, annotation, units and other semantic rules.

## Verification

The local tests exercise a four-file circuit with an import, a redeclaration, connections, and annotations. They also check Rcore materialization, archive reload, an edit made through the Intersect model API, negative fixtures, and Modelica 3.7 grammar cases. The pinned [Standard Library corpus](docs/coverage.md#standard-library-regression-corpus) adds 2,671 source round trips.

Instance elaboration and flattening are follow-on work. Their inputs remain in the authored model. Full type, variability, and annotation validation and simulation are separate milestones.
