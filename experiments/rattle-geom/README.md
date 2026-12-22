# rattle-geom (T-4537, B10)

A test of geometry in Rattle. It is not the product path: decision D1 gives the product geometry to
Solidcraft.

`tapered_box(width, depth, height, inset)` returns a triangle mesh in whole micrometers: 8 vertices,
12 triangles.

## What is proved

| Contract | Says |
| --- | --- |
| `refused` | `None` exactly if a size is 0 or above 1,000,000, or `2 * inset` is not smaller than the width and the depth |
| `shape` | the 8 vertices are the ones that the parameters give |
| `triangles` | the face list is the 12 triangles in [Lib.antt](geom/specs/Lib.antt), in that order |
| `closed` | each directed edge of a face is used once, and once in the opposite direction |
| `bounds` | the smallest and largest vertex coordinates are 0 and the size from the parameters |

The contracts are in [lib.rt](geom/src/lib.rt), their words in [Lib.antt](geom/specs/Lib.antt). There is no
hand-written proof, no axiom and no `requires`.

## Limits

- **The triangle list is a constant.** The `closed` proof is about that one list. It shows that each
  face edge joins two different existing vertices and is used once in each direction. It shows nothing
  about code that makes triangles. A test of the list can check the same property.
- `closed` does not say that the faces point outward, that the surface is in one piece, or that it
  does not cross itself. The trimesh check measures the volume for three parameter sets only.
- **The STL writer ([stl](stl/src/main.rt)) has no contract and is built with `proved = False`.** The proofs say
  nothing about the text of the file.
- The open shell is not here.

## Run

```sh
bash check.sh
```

It needs `uv`, Bazel 9.3.1 (`.bazelversion`) and a Rattle checkout. The tested Rattle commit is
`3237c1496bb7566637d2bacf51c67d8c984d4e56`. `MODULE.bazel` expects it at `/mnt/d/rattle/rattle`; for
another checkout, change `path` in `local_path_override`.

`JOBS` sets the `bazel` `--jobs` value (default 2). `BUILD_WRAPPER` is an
optional command put before each `bazel` command.

The theorem steps of the Rattle `core` library did not fit in a 6 GB memory cap. The passing run
reused the finished `core`, `global` and `alloc` proofs of an earlier build (same inputs). A first
build on a clean machine needs more memory; how much is not measured.
