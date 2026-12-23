# Iteration 5 — projects, timeline, speakers

Built from the feedback on v0.4.0. The new look is separate work.

1. **Projects as files.** Problem: work was hidden inside the app. Fix: a `.subtitler` file,
   chosen when the project starts. VERIFY: old projects open; a copied file is its own project;
   a file moved together with its video still finds it.
2. **Playback.** Problem: hard to hear one spot again and again. Fix: the Aegisub way, Space
   returns to the start. VERIFY: Space twice ends where it began; R stops by itself.
3. **Timeline.** Problem: zoom stops too early, no spectrogram. Fix: 60 pixels a frame,
   spectrogram in tiles. VERIFY: `.` moves exactly one frame.
4. **Speakers.** Problem: 4 people talk, also at once. Fix: tracks, styles, positions, number
   keys. VERIFY: two overlapping lines never cover each other, and the export looks like the preview.
5. **Dragging.** Problem: no sign of where a block lands. Fix: outline, shadow, snapping line;
   changes on release. VERIFY: letting go is one undo step.

Later: automatic speaker sorting, the new look.
