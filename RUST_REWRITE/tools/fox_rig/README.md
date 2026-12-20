# Forest-fox rig (offline authoring)

The rig authors her clips from ONE drawing: `assets/framefox/master.png` (the forest Zenko, 114x96).

- `rig.py` holds the parts and the controller.
  - Parts are masks on the master: three tails, the head, each ear and the body.
  - Each part moves by whole pixels only. Joins are refilled from the master.
  - Faces are drawn on top: eyes (open, half, shut, happy, sad, annoyed, surprised, curious, focus, sulk, look L/R/U), mouths (smile, frown, small, wide) and blush.
  - Key poses are blended with smoothstep easing and rounded to whole pixels, so she never jitters.
- `anim2.py` is the clip library. Effects (heart, sparkle, note, marks) come from the user's parts pack.
- To build:
  1. `python3 anim2.py` writes /tmp/rig/fr2.
  2. `python3 ../framefox_pack2.py /tmp/rig/fr2 ../../assets/framefox/frames.bin <sleep dir>:liedown,sleep,wake`
- To preview: `cargo run --release --example fox_gallery -- --list`, or pipe it to ffmpeg (see the example).
- What still needs matching art is listed in docs/FOX_ANIMATIONS.md.
