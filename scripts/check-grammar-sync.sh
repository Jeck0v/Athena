#!/usr/bin/env bash
# Every .ath file Athena parses must parse in tree-sitter-athena too (ADR 0005).
# The reverse is not checked: the editor grammar may be more lenient.
# Usage: scripts/check-grammar-sync.sh <path to tree-sitter-athena>   (after cargo build)
set -u
grammar_dir=$1
athena=$PWD/target/debug/athena
status=0
for file in examples/*.ath tests/fixtures/*.ath; do
    # A validation error (cycle, port conflict) still means valid syntax
    if "$athena" validate "$file" 2>&1 | grep -q 'Parse error'; then
        continue
    fi
    if ! (cd "$grammar_dir" && tree-sitter parse --quiet "$OLDPWD/$file" > /dev/null); then
        echo "::error file=$file::$file: Athena parses this file, tree-sitter-athena does not"
        status=1
    fi
done
exit $status
