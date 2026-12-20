# Poses from the 18 Dec asset sheet

The user's asset sheet (`assets/framefox/rig_sheet_2026-12-18.png`) was drawn from the forest Zenko. These scripts turn its poses into clips that sit beside the forest rig.

1. `slice.py SHEET` labels every piece on the green, writing /tmp/sheet3/lab.npy and fg.npy.
2. `conv.py` cuts a piece out and shrinks it to the forest master's pixel size (x0.42 for the poses).
   - It snaps every colour to the master's 24-colour palette.
   - It redraws a single 1px navy outline.
3. `grid.py 0.42 1,2,3,4,5,6,7,11 out.png` saves the poses as p<id>.npy and draws them on a 10px grid.
4. `srig.py` is the pose rig:
   - poses are placed with their feet on one baseline and the front paw on one line, so poses never jump;
   - whole-pixel part moves;
   - tail waves that lag toward the tip;
   - legs swing from fixed hips (rows shear, and the foot lifts by dropping knee rows);
   - colour-mixing dissolves between poses (every pixel stays fully opaque or clear).
5. `walk.py` is the standing rig. The far foreleg is a darker copy of the near one, because the sheet hides it.
6. `clips.py` is the clip library. It writes /tmp/s3w/fr plus meta.json, whose `_anchor` lines the clips up with the rig.
7. Pack both sets together:
   `python3 ../../framefox_pack2.py /tmp/rig/fr2 ../../../assets/framefox/frames.bin /tmp/s3w/fr:'*'`

Piece ids:
- poses: 1 stand, 2 sit, 3 reach/land, 4 crouch, 5 lie with eyes shut, 6 back view, 7 play bow, 11 sleep
- raised paw: legs 21 and 45
