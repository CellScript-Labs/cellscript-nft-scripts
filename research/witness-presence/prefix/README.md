# Witness-only prefix revision

The [compiler pin](compiler.rev) adds a shared group-aware predicate for
lock prefixes. This [source delta](checked.patch) reuses it for the same
absolute witness presence question. Follow the [parent setup](../README.md)
with this compiler pin and run `./replay.sh` here. The script checks the
unchanged control, all 124 candidate exits and the [full VM record](measurements.json).

Against the preceding checked predicate every group costs two to six
more cycles, zero to two more instructions, 16 more stack bytes and eight
more ELF bytes. All touched-page counts and transaction lengths match.
The zero overhead target stays open. The new code identities need fresh
deployment and signing analysis.
