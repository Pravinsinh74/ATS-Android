# Vorbis setup headers

Each file is one Vorbis setup header packet, named by its CRC32. An FSB5 Vorbis sample (the audio
inside the game's `.bank` files) stores no Vorbis headers, only this CRC32, so a decoder needs the
header from somewhere else.

These files were written by `tools/vorbis-setup`, which asks the open libvorbis encoder for the setup
header of a channel count, sample rate and quality. They hold libvorbis's own codebooks (BSD-3-Clause,
Xiph.Org Foundation, with the aoTuV and Lancer patches, also BSD-style). Nothing here was taken from
the game or from FMOD. The check is the name: a file is right when its CRC32 is the id a sample asks for.

| CRC32 | channels | rate | libvorbis quality | bytes |
|---|---|---|---|---|
| 355295ca | 1 | 48000 | 0.30 | 3189 |
| 571c7954 | 1 | 48000 | 0.60 | 3799 |
| 56e8ad09 | 1 | 48000 | 0.80 | 3920 |
| b62ad8df | 1 | 48000 | 0.90 | 4038 |
| c4c30a29 | 2 | 48000 | 0.30 | 3832 |
| be82e3b1 | 2 | 48000 | 0.60 | 3683 |
| 69ef6302 | 2 | 48000 | 0.80 | 3861 |
| 6d39bf3e | 2 | 48000 | 0.90 | 3908 |

These eight cover every Vorbis sample in ATS and ETS2 as installed on 2026-12-05 (`sound_survey`).
When a game update brings a new id, run `sound_survey`, then `vorbis-setup OUT_DIR <id>`.
