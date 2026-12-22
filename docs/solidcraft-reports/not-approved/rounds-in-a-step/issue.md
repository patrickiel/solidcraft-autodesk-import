# Two rounds in a step lower than twice their radius: no report, the importer's own case

Not for SolidCraft: both results are correct rounds. Kept as the small designs of the case.

A plate with a step of 10 mm, its inner and its outer edge rounded with 6 mm. The two rounds meet in an
S, and one of them has to move to let them: the first one made keeps its place.

| File | Rounds | SolidCraft 0.68.0 |
|---|---|---|
| `step-together.json` | both in one fillet, in either order of the edges | 7993.28638 mm³ |
| `step-outer-first.json` | two fillets, the outer edge first | 7993.28638 mm³ |
| `step-inner-first.json` | two fillets, the inner edge first | 8006.71362 mm³ |

In the three parts below Inventor made the rounds in the order in which the file names the edges. SolidCraft 0.62.0 refused such edges as
one fillet, so the importer asked for one fillet for each edge in the file's order, and got the file's
solid. 0.68.0 builds them as one, always as if the outer edge came first, and the importer no longer
tries the other way. Three parts of the corpus became inexact by it; built edge by edge on 0.68.0 all
three have the area and the number of faces of the file's solid again.
