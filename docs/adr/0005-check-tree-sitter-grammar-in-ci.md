# 0005. Check the tree-sitter grammar against Athena in CI

- Date: 2026-12-09
- Status: Accepted

## Context

Editor highlighting comes from [tree-sitter-athena](https://github.com/Jeck0v/tree-sitter-athena)
(`grammar.js`), used by the Zed extension. It mirrors `src/athena/parser/grammar.pest` by hand.
Nothing linked the two: a new directive in Athena would show as an error in the editor, unnoticed.

## Decision

`grammar.pest` stays the reference. The `grammar-sync` job in `test.yml` checks out
tree-sitter-athena and runs `scripts/check-grammar-sync.sh`: every `.ath` file in `examples/` and
`tests/fixtures/` that Athena parses must parse in tree-sitter too. `tests/fixtures/full_syntax.ath`
uses every keyword and option at least once, so a missing one fails the job.

The check goes one way: tree-sitter may accept more (a missing `SERVICES SECTION`, a keyword as
an unquoted value), since the editor parses files being typed and `athena` reports the error.

Rejected:
- Parse with tree-sitter in Athena too (one grammar): loses pest's error positions and `RULE_HINTS`.
- Generate one grammar from the other: a generator to maintain for about 60 lines of grammar.
- Move tree-sitter-athena into this repository: the Zed extension and its users point at that repo.

## Consequences

- Changing a directive in Athena: change `grammar.js` (and `queries/highlights.scm`) and push
  tree-sitter-athena first, or the job fails. Then bump `rev` in athena-zed-extension.
- The job checks the `main` branch of tree-sitter-athena, not the `rev` pinned by the Zed extension.
- Writing the check found one real bug: `IMAGE-ID "nginx` (unclosed quote) generated `image: '"nginx'`.
  It is now a parse error.
