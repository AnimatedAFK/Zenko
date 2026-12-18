# Handmade fox frames

Every frame comes from ONE master drawing: the user's forest reference (a kitsune sitting by
pines), cut out at its native pixel grid (~8.04 px per art pixel -> 156x156) and kept as
`assets/framefox/master.png` (114x96, 24 colours). Frames are whole-pixel edits of it only:
no resampling, no warping.

- ds.py: find the grid and sample each art pixel (median of its middle 4x4)
- seg.py / master.py: key her out of the forest by colour rules, fixed palette -> master.png
- frames.py: idle (tail sway by integer column offsets, 1 px breathing), blink, ear flick
- body.py + walk2.py: standing body built from her own haunch, chest, legs and tails; walk/run
- rest.py: run, happy hop, groom, lie down, sleep, wake (writes /tmp/fx4/fr/<clip>_<i>.png)
- then: tools/framefox_pack.py /tmp/fx4/fr assets/framefox/frames.bin (needs meta.json: n, fps)

The scripts use /tmp/fx4 paths from the session that made them; adjust before rerunning.
