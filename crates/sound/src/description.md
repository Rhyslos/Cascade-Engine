# sound/src

Sound files read safely and played.

## Already here, use it

- **Opening a sound file:** `read.rs`: never past its limits, never crashing on a damaged one

## The files

| File | What it's for |
| --- | --- |
| `lib.rs` | What the crate offers. |
| `read.rs` | Reading WAV and Ogg files, short ones whole and long ones as they play. |
| `overview.rs` | A sound's loudness over its length, for its picture. |
| `vorbis_check.rs` | Refusing damaged or greedy Ogg files before they're read. |
| `vorbis_stream.rs` | Reading an Ogg a packet at a time. |
| `device.rs` | The sound card, a test one or none, and the Library's preview. |
| `game.rs` | The game's sounds and music: starting one as `How` says, which gives way when too many play, and the player's volumes. |
| `tests.rs` | The crate's tests. |
