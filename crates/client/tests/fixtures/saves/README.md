# Golden saves

Each folder holds the character, account, world-progress and settings files written by the
save code of one older commit (oldest first: 074fdc8, the first build that writes character
save v5 and runs; b1f64e6 professions; 2ceb930 cosmetics round 3; 0190feb co-op trades;
a836e30 the Sounding). `tests/save_compat.rs` loads every one with the current build and fails
if a value is lost (documented migrations aside).

They were made by `make.sh <commit>...`: it extracts each commit with `git archive`, drops
`golden_dump.rs.txt` in as an integration test (the same character, account, progress and
settings set up through that commit's own API) and runs it. Never regenerate an existing
folder from a newer commit: add a new one.
