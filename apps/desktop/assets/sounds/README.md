# The app's sounds

Two sounds, one instrument: a felt-mallet marimba note, made by `scripts/sounds.sh` (ffmpeg
and uv; the polish is `scripts/sounds.py`). When each plays, and when it doesn't:
`apps/desktop/src/sounds.rs`.

| Sound | Plays when | Made from |
| --- | --- | --- |
| `agent-take.wav` | an agent takes control of a window (desktop) | the note, then a major third above it, 100 ms apart, 400 ms |
| `agent-release.wav` | the agent finishes, is stopped or goes quiet (desktop) | the same two notes, falling |

Each is matched at -27 LUFS, with peaks around -17 to -20 dBFS.

## The source

`source/felt-marimba.mp3` is take 1 of 4 from ElevenLabs Sound Effects (`eleven_text_to_sound_v3`,
0.8 s, prompt influence 0.5), generated on 2026-11-30 in the flow "Darkline sounds, round 2"
(flow `9ZWUKCWnKMzNzFxLjALS`, node `y96dknU7xGe0EwCLPJrq`, generation `PPi7eNr8QgZOWpl00k7X`),
with this prompt:

> Single soft felt-mallet marimba note, warm low-mid tone, gentle rounded attack, short natural decay, close-mic in a small wooden room

The owner chose it from three polished sets (felt marimba, soft vibraphone, sine and wood), made
from 32 takes of eight prompts in that flow. The generator doesn't make clean intervals, so the
agent's pair is this note at two pitches.

ElevenLabs' terms allow shipping it in the app (confirmed by Lanti's owner, 2026-12-22).
