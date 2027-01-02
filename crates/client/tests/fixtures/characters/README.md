# Characters of the released versions

Each file is a character as the game of that version saved it, nobody's: made at the version's tag, in a
game without a window and a profile of its own, and left as it was. Never edit them; for another version
add a file. `tests/old_worlds.rs` loads them.

```text
godot --headless --fixed-fps 60 --path godot --quit-after 900 -- --solo --zone=hub --name=Ada \
  --profile=items --rare=off --no-access-step --world-event=vigil@hub:100000:60 \
  --console="waitfor alive; kit 26; level 31; equip gloamreap_scythe legendary 40; give copper_ore 30; give red_tonic 3; quest shardcrown active 2; quest hammer_proof done; wait 2; coins 4321"
```

`v0.4.1-finished.json` is another one: somebody who had done all there was up to act six, made by
`make_finished.rs.txt` (its head says how), with what each of its things was worth then in
`v0.4.1-finished-worth.json`.
