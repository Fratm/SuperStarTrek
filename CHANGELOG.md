# Changelog

## 1.3.0

- Leaderboard: the top 10 captains, each with their best game. Shown after every
  finished game, and from the opening question with `scores`.
- Each tournament number has standings of its own. They replace the "Do you want
  your score recorded?" question at the end.
- Dates on plaques and in the log are in local time, not UTC.
- Rows of stars fit a 40-column screen.
- Fixed: ramming an enemy while escaping a supernova counted it twice, which
  could leave the Klingon count wrong and the game unwinnable. The C version did
  this too.
- Fixed: a time warp back to before you lost the Enterprise gave the Faerie
  Queene's brig too much room.
- Saved games from 1.2.0 still work.

## 1.2.0

First Rust version, ported from the C BBS Door Version 1.1.0. See "Differences
from the C version" in the README.
