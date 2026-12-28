# Rules

The kernel checkers read a book. They do not change it.

- Hole too short: the hole length in millimetres is below the scale minimum. Equal to the minimum is allowed.
- Gap too short: the space after a hole, on the same track, is below the scale minimum inter-hole length.
- Overlap: two holes on the same track share time. A hole that ends on the microsecond the next one starts overlaps.
- A MIDI note that is not on the scale cannot become a hole.
- Punch constraints come from the scale, in millimetres, converted with the paper speed.
- An edit is one undo step. Undo restores the previous holes.
- A dirty close or an overwrite returns needs_confirm unless the call sets confirm.
