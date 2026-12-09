# Occlusion culling on a Quest (recall)

A headset's stereo world pass has no indirect multi-draw for a second phase, so it culls from
results read back alone (`gfx/cull.rs`, `Cull::recall`): each section's box is drawn in the pass
with the depth test forced early, a box that passes writes the frame's stamp to a storage buffer,
and the result is read back a few frames later. A section whose last result did not see it is
left out and tested every frame; the others are drawn and retested in turn. A section that comes
into sight is drawn when its result is back.

## Switch

VR Settings, Rendering (and Visor's rendering page): **Occlusion Culling (restart)**, the saved
`horizonOcclusionCulling`, on by default. `HORIZON_QUEST_OCCLUSION=0` or `1` in `launch.txt`
wins. The Quest 3/3S graphics preset turns it on. The log says
`Quest occlusion culling from read back results: true` when the renderer takes it.

## Measured on a Quest 3

2026-12-08, Quest 3, 120 Hz, eyes 1680x1760, 16 chunks, multiview into the native array, no
foveation; the headset lay on a desk looking into tall grass at arm's length, so most of the
world behind was hidden.

| Run | FPS (of 120) | App GPU ms | Draw calls | Indices |
| --- | ---: | ---: | ---: | ---: |
| Occlusion off | 82.3 | 9.47 | 1,878 | 1,792,102 |
| Occlusion on | 120.2 | 5.44 | 425 | 325,122 |

The two screenshots (both eyes) are the same. Where the view is open (a plain) there is less to
hide and the gain is smaller.

Again with the setting itself (the saved key, not the environment variable), the head-turn margin
and the blind-GPU stop in, same place: on by default 120.1 FPS and 5.48 ms of app GPU, off 80.2 FPS
and 9.79 ms. The margin costs nothing measurable with the headset still.

## A few frames late, so the boxes grow

A result is used about four frames after its test (`READBACKS` and the frame that draws). A
section about to come out from behind an occluder (the head turning, the player moving) must be
seen by its test that much earlier, or it shows up a few frames late as a hole. So the stereo
pass's boxes grow (`Cull::set_margin`, `recall_margin`):

- by 0.03 per block of distance with the eyes still (about 1.7 degrees), and at least 0.75 of a
  block near the eyes;
- plus the tangent of four frames of the eyes' turn between frames (`quest_render.rs`
  `RecallMotion`): a degree a frame adds about 4 degrees;
- plus four frames of the eyes' travel over 1.5 blocks (`cull::RECALL_NEAR_EDGE`): what an
  edge hides changes by the eyes' travel over its distance, so the rim of a ravine or a cliff
  under the eyes uncovers the most. Flying in creative (10.9 m/s at 120 Hz) adds about 14
  degrees; walking, about 5. Without it, flying over a ravine showed its walls a few frames
  late, as white flashes of sky (a player's report, 2026-12-08);
- the turn and the travel are the largest of the last four frames (the head and the camera,
  the head's own moves in the room included), not only the last one's;
- a camera moving more than 0.3 m between frames (36 m/s at 120 Hz: a fast flight, an elytra)
  draws every section until it slows.

## Stopping when the GPU does not see the boxes

An earlier Quest 3S system ran none of the boxes' fragments: every result saw nothing, every
section counted as hidden, and most of the world went missing. Now 8 results in a row of at
least 64 boxes that saw none stop recall for the session, with the log line
`Quest occlusion culling: 8 results in a row saw none of their boxes; off for this session`.
A working GPU sees some boxes in nearly every result: the drawn sections are retested in turn,
and boxes around the eyes count as seen untested.

## Not checked on a device yet

- With the head moving: whether terrain edges show holes for a frame or two when turning the
  head fast. If they do, turn the setting off and report it.
- Flying over a ravine with the travel margin (the flashes a player saw before it).
- A Quest 3S on the current system.
- Long sessions (the readbacks' memory is fixed: three buffers).
