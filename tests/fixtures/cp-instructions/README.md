# Crease-pattern instructions fixtures

## frog-lily

The traditional frog base, continued to the flat stage of the traditional lily, before the petals are curled. It is the `frog-lily` benchmark of `docs/specs/2026-12-22-crease-pattern-instructions-design.md` (section 4).

No crease pattern of this model was found to copy, so the sequence was folded forwards in the Fold engine, with the engine's own moves, from a blank square. The sequence is traditional. The steps and their parameters were chosen for this fixture.

The same engine makes this crease pattern and later checks it. That makes `frog-lily` weaker evidence than the kabuto, the crane and the modern benchmark, whose crease patterns come from outside. Say so wherever its results are reported. A fold on paper by the owner (spec section 8.6) is the outside check.

### Files

- `frog-lily.osf` is an Ori Studio project. Its fold sequence holds the 54 steps. Open it with File ▸ Open in the Fold workspace and step through the strip to fold along. Every step stores the `fs1` fingerprint of the paper it lands (`expect`), so the app shows each step as unchanged.
- `frog-lily.fold` is the crease pattern of the last step, in FOLD format. Coordinates are the unit sheet frame, y up. `B` is the paper's edge, `M` and `V` are folded creases, and `F` is a crease that is flat at the end. For each `F` crease, `oristudio:edges_fold_direction_hint` holds the letter it remembers (1 mountain, 2 valley). Ori Studio reads FOLD with y down, so Edit shows this pattern mirrored.
- `frog-lily.authored.json` records the engine version (`FOLD_ENGINE_VERSION`), the `fs1` of every step, and the last step's canonical keys (`crates/oristudio-fold-wasm/src/canonical.rs`). `final.layerOrder` gives the position of the authored layer order among the orders that `frog-lily.fold` folds to, in the engine's enumeration (`Completions::picks`, index from 0).

At engine version 9, the pattern has 46 mountain, 86 valley and 36 flat crease segments. Import finds 7056 valid layer orders for it. The authored order is index 5861 of them.

### Regenerating

`crates/oristudio-fold-wasm/tests/cp_instructions_frog_lily.rs` replays `frog-lily.osf` through the Fold bridge. It fails if a step lands a paper other than its `expect`, or if `frog-lily.fold` or `frog-lily.authored.json` differs from what the replay produces. It then imports `frog-lily.fold`, completes its layer orders, and checks that one of them is the authored state (the canonical keys without the view's, since an import starts front up).

After a change to the sequence or to the engine, write the two files again:

```sh
REGENERATE_FROG_LILY=1 cargo test -p oristudio-fold-wasm --test cp_instructions_frog_lily
```

A step's `expect` is not rewritten. When the test reports that a step lands another paper, put the fingerprint the failure names in that step's `expect`.

### The steps

The step numbers are the cards in the Fold workspace. "Book fold" means: turn one layer over along the centre line, like the page of a book.

**Preliminary base (1 to 5).**

1. Valley fold the square in half along its diagonal.
2. Valley fold the triangle in half. Four layers.
3. Squash the top flap into a square.
4. Turn over.
5. Squash the other flap. This is the preliminary base, with the closed point (the paper's centre) at one end and the four corners at the other.

**Frog base (6 to 29).** Hold the closed point at the top.

6. Squash one flap: lift it upright, open it, and press it flat with its folded edge on the centre line.
7. Book fold the left half of the squashed flap over to the right. The next flap shows.
8. Squash that flap.
9. Turn over.
10. Squash the flap on top.
11. Book fold the right half of the squashed flap over to the left.
12. Squash the last flap. All four flaps are squashed.
13. and 14. Precrease: fold each lower edge of the front flap to the centre line, through that flap only, and unfold.
15. Petal fold the front flap along the line between the upper ends of the two precreases.
16. and 17. Book fold two layers from left to right, so that the next squashed flap lies centred on top.
18. to 20. Precrease both lower edges and petal fold, as in 13 to 15.
21. Turn over.
22. to 24. Precrease both lower edges and petal fold.
25. and 26. Book fold two layers from left to right.
27. to 29. Precrease both lower edges and petal fold. This is the frog base.

**Lily, to the flat stage (30 to 54).** Hold the closed point at the bottom. A plain face is a face with no petal fold on it.

30. Book fold one layer, so that a plain face shows.
31. and 32. Fold the two lower edges of the top layer to the centre line.
33. and 34. Book fold two layers. The next plain face shows.
35. and 36. Fold the two lower edges of the top layer to the centre line.
37. Turn over.
38. Book fold one layer. The next plain face shows.
39. and 40. Fold the two lower edges of the top layer to the centre line.
41. and 42. Book fold two layers. The last plain face shows.
43. and 44. Fold the two lower edges of the top layer to the centre line. All four faces are narrow.
45. Fold the top petal down, along the line where the narrowed edges end.
46. Turn over.
47. Fold the top petal down.
48. and 49. Book fold two layers. A face with its petal still up shows.
50. Fold the top petal down.
51. Turn over.
52. and 53. Book fold two layers. The last face with its petal up shows.
54. Fold the last petal down. This is the lily, flat, before the petals are curled.

### What the engine refused while authoring

On the squashed flap, a petal fold named only by its hinge's two ends, with no precreases, is refused with `petal_no_flap` (cause `no_corner`, detail `past_corner`). With no precrease to follow, the engine takes each kite crease as the bisector of the hinge and the flap's closed edge, as on the bird base. On a squashed flap these two creases meet above the flap's lower point, so paper lies beyond them. Precreasing the lower edges to the centre line first (steps 13 and 14), which is also the traditional order, gives the engine the kite creases, and the petal fold lands.

The other refusals met while authoring were mistakes in the inputs, not limits of the engine: a squash named by a point on the flap's lower layer (`squash_flap_covered`), a petal point on a crease (`witness_not_in_face`), and an axiom fold without its stored root (`root_missing`).
