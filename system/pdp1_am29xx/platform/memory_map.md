# pdp1_am29xx memory map

| Address (octal) | Use |
|---|---|
| 0000–0003 | sequence break: AC, OV'EXT'PC and IO are saved at 0, 1, 2; the break routine starts at 3 |
| 0100–0101 | `cal` saves AC at 0100 and continues at 0101 |
| 0000–7777 | 4096 words of core (bank 0); banks 1–15 (to 177777) with the Type 15 extension |

The RIM loader that read-in mode starts is wherever its tape puts it;
Spacewar!'s loads at 7751 and jumps there.

A target image for compiled Rust is not defined yet: the backend is gated
on ai_engineer#185.
