# sound/tests/data

Small Ogg Vorbis files the sound crate's tests read.

| File | What it's for |
| --- | --- |
| `silence_22k.ogg`, `tone_mono_44k.ogg`, `tone_stereo_48k.ogg`, `tone_six_channels.ogg` | Good files, of different speeds and channels. |
| `tone_many_pages.ogg` | Four seconds on four pages, for moving about in. |
| `huge_codebook.ogg`, `huge_comment_count.ogg` | Damaged: their headers claim far more than they hold. |
| `chained_huge_codebook.ogg` | A good sound followed by a damaged one. |
| `chained_after_stray_byte.ogg` | A good sound, a stray byte, then another. |
