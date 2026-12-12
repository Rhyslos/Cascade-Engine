# sound/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The crate's front door: what it offers (`SoundDevice`, reading, `game`). |
| `read.rs` | Reading sound files: WAV and Ogg by their first bytes, not their names; files up to 256 MB, 8,000 to 192,000 samples a second, up to 8 channels (more mixed down to one); sounds up to 10 minutes (and 128 MB of samples) decoded into memory, longer ones measured once and streamed from their file as they play. Damage never crashes: a cut-off WAV keeps its whole frames, samples that aren't numbers are silence, and everything else is a plain reason (`ReadError`). |
| `ordinary_file.rs` | The one way a sound file is opened: only an ordinary file, never a link to a device (which never ends) or a pipe (which waits for ever) named like a sound. |
| `overview.rs` | Each sound's loudness over its length, made as it's decoded; it also counts the frames. |
| `vorbis_check.rs` | Checks an Ogg's headers before `lewton` reads them, refusing counts that can't fit in the file (which would ask for far more memory than there is), chained Oggs and stray bytes between pages. |
| `vorbis_stream.rs` | Reads an Ogg's pages and packets itself and hands `lewton` one packet at a time, from the one stream checked; moving in a file opens it afresh through the check. |
| `device.rs` | The sound device: Kira on the sound card, a test device (for tests, with no sound card), or a silent one when there's none, so the editor carries on. The Library's preview plays on a track of its own, which the game never touches. A long sound's file is opened on Kira's own thread as it starts, never in the frame. `time_mixing` is the speed test's sound: many tones playing at once on the test device, mixed for a second of sound as fast as the computer can, the time for one game frame of it. |
| `game.rs` | The game's sounds: one-shots at a volume and to the left or right (at most `MAX_PLAYING` at once), one music track that loops and gives way to the next with a fade (the same music again carries on at its new volume), paused with the game and faded out on Stop. `decibels` turns game code's volumes (1 as the file is, 0 silent, up to `LOUDEST`) into Kira's; `placed` works out a sound's volume and side from where it is against the listener, none past its reach. |
| `tests.rs` | Tests: reading WAV and Ogg at their edges and refusing what's outside them, damaged files never crashing (fuzzed), long sounds streamed, only ordinary files opened, the test device previewing, and the game's sounds: volumes, placing, the most at once, music giving way and Stop. |
