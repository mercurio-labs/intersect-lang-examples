# Modelica 3.7 coverage

The normative baseline is [Modelica Language Specification v3.7](https://github.com/modelica/ModelicaSpecification/releases/tag/v3.7), commit `b7361fab8cad41971d2fe55e329f09c951d3a090`. The production names below follow [Appendix A](https://specification.modelica.org/maint/3.7/modelica-concrete-syntax.html).

The fixture column identifies examples that exercise each production. These examples check the source graph and spelling round trip. The files in `positive` are syntax probes and may contain incomplete simulation models. The [circuit](../tests/fixtures/circuit/Bench) exercises a cross-file package, imports, declared types and connections. The [syntax negatives](../tests/fixtures/negative/syntax) exercise rejection. The [validation negatives](../tests/fixtures/negative/validation) exercise name checks after parsing.

## A.1 Lexical conventions

| Lexical unit | Source representation | Fixtures |
| --- | --- | --- |
| `IDENT` | Raw spelling, with a normalized key for declaration analysis | [Expressions.mo](../tests/fixtures/positive/Expressions.mo), `_identifier2`, `x` |
| `Q-IDENT` | Quoted spelling, distinct from an unquoted spelling | Expressions, `'x'` and `'question\?'` |
| `NON-DIGIT` | ASCII letter or underscore | Expressions, `_identifier2` |
| `DIGIT` | ASCII decimal digit | Expressions, identifier suffixes and numeric literals |
| `Q-CHAR` | Allowed printable characters inside quoted identifiers | Expressions, `'has space'`, `'question?'`. [BadQuotedIdentifier.mo](../tests/fixtures/negative/syntax/BadQuotedIdentifier.mo) probes rejection. |
| `S-ESCAPE` | Allowed escapes in quoted identifiers and strings | Expressions, `text`. [BadStringEscape.mo](../tests/fixtures/negative/syntax/BadStringEscape.mo) probes rejection. |
| `STRING` | Quoted spelling in expressions and descriptions | Expressions, `text`, `multiline` |
| `S-CHAR` | Unicode scalar in the string token | Expressions, `text`, `multiline` |
| `UNSIGNED-INTEGER` | Decimal digit spelling | Expressions, `magnitude` |
| `UNSIGNED-REAL` | Decimal or exponent spelling | Expressions, `13.`, `.13E+2`, `1e-2`, and `1.-2` |
| Comments and spacing | Source trivia with separate authored description and annotation nodes | Expressions, opening comments. [NestedComment.mo](../tests/fixtures/negative/syntax/NestedComment.mo) probes rejection. |

## A.2.1–A.2.5 Declarations and modifications

The fixture names **Classes**, **Control**, **Expressions**, and **Features37** refer to the files in [positive](../tests/fixtures/positive). **Circuit** refers to the Bench package and its split files.

| Production | Source representation | Fixtures |
| --- | --- | --- |
| `stored-definition` | File root with ordered top-level classes | Classes, Control, Circuit |
| `within-clause` | Empty or named clause, distinct from omission | Classes and Circuit package for empty, Circuit members for named, Control for omitted |
| `class-definition` | Class restriction, prefixes and specifier | Classes, Circuit |
| `class-prefixes` | Restriction and flags for specialization | Classes, Circuit |
| `class-specifier` | Long, short, enumerated or derivative specifier | Classes |
| `long-class-specifier` | Composition and closing name, with a variant for `class extends` | Classes, `Extended.Cell` and `Standalone` |
| `short-class-specifier` | Alias or enumeration | Classes, `Vector`, `Axis` |
| `der-class-specifier` | Function type with an ordered argument list | Classes, `slope` |
| `base-prefix` | Optional alias direction | Classes, `RealInput` and `RealOutput` |
| `enum-list` | Ordered literals | Classes, `Axis` |
| `enumeration-literal` | Identifier and description | Classes, `Axis.x` and `Axis.y` |
| `composition` | Ordered declaration, equation, and algorithm sections plus external and annotation clauses | Classes, Control, Circuit |
| `language-specification` | External language string | Classes, `externalValue` |
| `external-function-call` | Name, argument list, and optional output | Classes, `externalValue`, `externalWithoutOutput`, `external0` |
| `element-list` | Ordered declarations in an element section | Classes, Circuit |
| `element` | Import, extension, component or nested class with declaration prefixes | Classes, Circuit |
| `import-clause` | Qualified path, optional alias, wildcard, or selection | Classes, `Extended`, Circuit, `Loop` |
| `import-list` | Ordered selected names | Classes, `Extended` |
| `extends-clause` | Type and optional inheritance modifications and annotation | Classes, `Extended`, Circuit, `LinearLaw` |
| `constraining-clause` | Constraining type with optional class modification | Classes, `Base` and `ComponentRedeclaration` |
| `class-or-inheritance-modification` | Modification on an extension | Classes, `Extended` |
| `argument-or-inheritance-modification-list` | Mixed ordered entries | Classes, `Extended` |
| `inheritance-modification` | Removal of a named component or connection | Classes, `Extended` |
| `component-clause` | Type, dimensions, prefixes, and ordered declarations | Classes, Circuit |
| `type-prefix` | Flow/stream, variability and direction | Classes, Circuit |
| `component-list` | Ordered declarations sharing a type clause | Classes, `Extended`, Circuit, `Components` |
| `component-declaration` | Name, dimensions, modification, condition and description | Classes, `Extended` |
| `condition-attribute` | Condition expression on a declaration | Classes, `Extended.q` |
| `declaration` | Identifier, optional dimensions and modification | Classes, `Extended.w` |
| `modification` | Class arguments and/or a binding | Classes, `ComponentRedeclaration`, Circuit, `Loop` |
| `modification-expression` | Binding expression or a removal with `break` | Classes, `Extended`, Circuit, `Loop` |
| `class-modification` | Parenthesized ordered entries, possibly empty | Classes, `Extended`, Circuit, `Loop` |
| `argument-list` | Ordered class-modification arguments | Classes, Circuit |
| `argument` | Modification, replaceable entry, or redeclaration | Classes, `ComponentRedeclaration`, Circuit, `Loop` |
| `element-modification-or-replaceable` | Ordinary/replaceable entry with optional prefixes | Classes, `Vector`, `ComponentRedeclaration` |
| `element-modification` | Qualified modified name, optional modification and description | Classes, `ComponentRedeclaration` |
| `element-redeclaration` | Short class or single component declared in a modification | Classes, `ComponentRedeclaration`, Circuit, `Loop` |
| `element-replaceable` | Replaceable short class or single component with a constraint | Classes, `ComponentRedeclaration` |
| `component-clause1` | Single component in a modification argument | Classes, `ComponentRedeclaration` |
| `component-declaration1` | Declaration and description in a modification argument | Classes, `ComponentRedeclaration` |
| `short-class-definition` | Short class restricted to a modification site | Classes, `ComponentRedeclaration`, Circuit, `Loop` |

## A.2.6 Equations and statements

| Production | Source representation | Fixtures |
| --- | --- | --- |
| `equation-section` | Ordered equations with an initialization flag | Control, Circuit |
| `algorithm-section` | Ordered statements with an initialization flag | Control |
| `some-equation` | Typed equation with optional description | Control, Circuit |
| `equation-or-procedure` | Equality or procedure call | Control, `assert`, Features37, `initialState` |
| `simple-equation` | Left and right expressions | Control, Circuit |
| `statement` | Typed statement with description | Control, Features37 |
| `statement-or-procedure` | Call, component assignment or derivative assignment | Control, Features37 |
| `function-call` | Callable reference and argument list | Control, `outputs()`, `fixtureProcedure(x)` |
| `if-equation` | Ordered branches and optional else list | Control |
| `if-statement` | Ordered branches and optional else list | Control |
| `for-equation` | Ordered iterators and equation body | Control |
| `for-statement` | Ordered iterators and statement body | Control |
| `for-indices` | Ordered index list | Control, nested algorithm iteration |
| `for-index` | Identifier and optional iteration range | Control, `i` and `j` equation loops |
| `while-statement` | Condition and ordered body | Control |
| `when-equation` | Condition and ordered event branches | Control, Features37 |
| `when-statement` | Condition and ordered event branches | Control |
| `connect-equation` | Two component references and optional description/annotation on the containing equation | Circuit, `Loop`, Classes, `Extended` |

## A.2.7 Expressions

| Production | Source representation | Fixtures |
| --- | --- | --- |
| `expression` | Simple expression or ordered conditional branches | Expressions, `comparison` |
| `simple-expression` | Logical expression or start, optional step and stop range | Expressions, `sumRange`, Control |
| `logical-expression` | Disjunction nodes | Expressions, `logic` |
| `logical-term` | Conjunction nodes | Expressions, `logic` |
| `logical-factor` | Optional logical negation | Expressions, `logic` |
| `relation` | Binary comparison | Expressions, `logic` and `comparison` |
| `relational-operator` | Operator spelling | Expressions, all six comparison spellings |
| `arithmetic-expression` | Ordered unary/additive operators and operands | Expressions, `arithmetic`, `dotted` |
| `add-operator` | Scalar or dotted addition/subtraction | Expressions, `arithmetic`, `dotted` |
| `term` | Ordered multiplicative operations | Expressions, `arithmetic`, `dotted` |
| `mul-operator` | Scalar or dotted multiplication/division | Expressions, `arithmetic`, `dotted` |
| `factor` | Primary with optional scalar or dotted power | Expressions, `arithmetic`, `dotted` |
| `primary` | Literal, special expression, call, reference, grouping/selection, tuple, array, or matrix | Expressions, Control, Features37 |
| `unsigned-number` | Integer or real with optional unit | Expressions, Features37 |
| `unit-of-measurement` | Quoted source spelling with a parsed unit expression when valid | Features37 |
| `type-specifier` | Named type with an optional global qualifier | Classes, `Extended.x` |
| `name` | Ordered qualified name segments | Classes, Circuit |
| `component-reference` | Qualified path, with optional subscripts per segment | Expressions, `dereference`, Circuit, `Loop` |
| `result-reference` | Dedicated parser for component, time and derivative references. Annotation expressions retain equivalent call/reference syntax. Embedded references remain in their strings for consumers to extract. | Features37, `Documentation.figures`, and `tests/grammar_details.rs` |
| `function-call-args` | Argument group for zero or more arguments | Control, Expressions |
| `function-arguments` | Positional, named, reduction or partial-application arguments | Expressions |
| `function-arguments-non-first` | Remaining ordered arguments, with named arguments at the end | Expressions, `usingMixed` and `higherB` |
| `array-arguments` | Explicit values or a comprehension | Expressions, `vector` and `squares` |
| `array-arguments-non-first` | Remaining explicit array values | Expressions, `vector` |
| `named-arguments` | Ordered named arguments | Expressions, `usingNamed` |
| `named-argument` | Argument identifier and argument value | Expressions, `usingNamed` |
| `function-argument` | Expression or partial application | Expressions, `higherA` and `higherB` |
| `function-partial-application` | Type and named arguments inside a function-valued argument | Expressions, `higherA` and `higherB` |
| `output-expression-list` | Ordered expression slots, including omissions | Control, `(x, , z)` and `(, x, )` |
| `expression-list` | Ordered expressions in a matrix row or external call | Expressions, `matrix`, Classes, `externalValue` |
| `array-subscripts` | Ordered indices in brackets | Expressions, `row` and `dereference` |
| `subscript` | Full-dimension colon or index expression | Expressions, `row`, `sample` |
| `description` | Description strings plus optional annotation | Classes, Circuit |
| `description-string` | Ordered string tokens concatenated with `+` | Classes, package description |
| `annotation-clause` | Ordered class-modification structure | Features37, Circuit |

## Source and instance rules

A metamodel can preserve a construct before an implementation can prove all the conditions on its use. The following table identifies what each specification chapter contributes to this package. Structural Rcore validation covers types, cardinalities and containment. Declaration analysis covers a subset of compile-time source checks.

| Specification scope | Source analysis and preserved information | Follow-on |
| --- | --- | --- |
| Ch. 2 Lexical structure | Identifier forms, reserved words, token boundaries, quoting and escapes | |
| Ch. 3 Operators and expressions | Grammar, operator trees and literal spellings | Type/shape compatibility, variability propagation and built-in overload rules |
| Ch. 4 Classes and declarations | Class restrictions, prefixes, elements, authored order, closing names, duplicate declarations and protected qualified access | Restrictions and balance across inherited and instantiated elements |
| Ch. 5 Scoping and flattening | Qualified names, imported symbols and declaration links materialized in a separate Rcore analysis resource | Effective scope under modifications and redeclarations, instance-hierarchy `inner`/`outer` lookup and flattening |
| Ch. 6 Type relations | Type references, inheritance and constraints | Type equivalence, subtyping and compatibility across instantiated types |
| Ch. 7 Inheritance and redeclaration | Extends, binding modifications, removals, and replaceable/redeclare syntax | Merging, constraint checks, final overrides and inherited contents |
| Ch. 8 Equations | Equation kinds, descriptions, branches, initialization sections and restrictions on which class kinds may declare equations | Equation type rules, balance, reinitialization and event semantics |
| Ch. 9 Connectors | Connector classes, flow/stream prefixes and connect endpoints | Connection sets, expandable connector synthesis, restrictions and generated equations |
| Ch. 10 Arrays | Array dimensions, constructors, ranges and full slices, with a check that `end` occurs in a subscript | Size/shape inference, rank and bounds checks, vectorization and expansion |
| Ch. 11 Algorithms | Ordered statements, loops, event branches and assignment targets, with placement checks on `break` and `return` | Remaining control flow legality, uniqueness and initialization rules, time and event semantics |
| Ch. 12 Functions | Function declarations, purity flags, calls, partial application, differentiation and placement checks on external declarations | Call typing, purity propagation, record constructor synthesis and external linkage |
| Ch. 13 Packages | Authored package declarations, `within`, imports, direct constant-only component checks and supplied multi-file namespace | Platform library-path discovery, full package layout/version rules and resource loading |
| Ch. 14 Operator overloading | Authored operators and calls with a check for operator declaration inside an operator record | Candidate selection, conversions and resolution over operand types |
| Ch. 15 Streams | Authored stream declarations and references | Stream compatibility and flattening translation |
| Ch. 16 Clocks | Clock-related declarations and calls in ordinary source structures | Partition inference, clock restrictions and synchronous execution |
| Ch. 17 State machines | State declarations and transition/initial-state calls in the source graph | State machine constraints, elaboration and execution |
| Ch. 18 Annotations | Open structured payload for all annotation names, including standardized and vendor entries | Element-specific applicability, schemas, evaluation, result-string interpolation, and rendering |
| Ch. 19 Units | `parse_unit` represents `unit-expression`, `unit-numerator`, `unit-denominator`, `unit-factors`, `unit-factor`, and `unit-exponent`. The `unit-operand`, `unit-prefix`, `unit-symbol`, and `unit-char` spellings are captured in each symbol token. Unitful numbers include their authored suffix. | Registry interpretation of prefixes and symbols, and compatibility and conversion across expressions |
| Ch. 20 Standard Library | External regression corpus | Library distribution and simulation |
| Appendices B and C | Source inputs retained for later elaboration | DAE representation and stream equation derivation |

## Intersect Text integration probe

An offline Intersect Text NativeV82 probe admitted quoted identifiers, Modelica numeric forms beside dotted operators, left-associated actions, and omitted tuple slots. The default WorkbenchV1 profile declined the probe's explicit lexical policy. This package uses a native Modelica parser and writer with the shared Intersect Model substrate. The NativeV82 probe covered representative grammar slices.

## Standard Library regression corpus

The [Modelica Standard Library v4.1.0](https://github.com/modelica/ModelicaStandardLibrary/releases/tag/v4.1.0) release is based on Modelica 3.6. The source archive contains 2,671 `.mo` files, including 2,552 under `Modelica/`. The local suite exercises 3.7 syntax independently through Features37 and the unit-expression tests.

The exact MSL commit is `8ae3d35c24e519cb2996cab20f3b13daf2b0c50a`. The GitHub tag archive downloaded for the local corpus had SHA-256 `39b0b3bbb8fc5f2ef3e436a4a0d635d764b890bf968e64ff4e15e558515fc430`. All 2,671 files passed parsing and structurally equivalent source round trips in the local corpus run. The archive also contains historical test packages and models with deliberate semantic errors, which are useful for syntax regression independently of source analysis.

To repeat the check, unpack the [tag archive](https://github.com/modelica/ModelicaStandardLibrary/archive/refs/tags/v4.1.0.tar.gz) outside this package. From the package root, run the ignored corpus test with the extracted directory as the input.

```sh
MODELICA_MSL_410=/path/to/ModelicaStandardLibrary-4.1.0 \
  cargo test --locked --offline --test msl_corpus -- --ignored
```
