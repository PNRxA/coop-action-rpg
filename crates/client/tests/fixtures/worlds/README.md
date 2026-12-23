# Worlds of older versions

Each folder holds what one version left behind: a server's data folder (`data/`), a player's
`player_key.json` (made for this, nobody's) and their `character.json`, with goods under way in every
stage. `tests/old_worlds.rs` tells the story and goes on with it in the current build.

They were made by `make_fixture.rs.txt`, run as an integration test of the client at the commit of
that version (v23: fa8b2b06, v24: 5145e96f): real server, real client, their own savers.
The backups (`.prev`, `.1`) and the lock file were left out. Never edit them; for another version add
a folder.
