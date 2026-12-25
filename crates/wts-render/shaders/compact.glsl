// Draw-command compaction (src/compact.rs): the culling decides, per draw slot, which command
// lists the draw goes to; counts per group of 64 slots and two prefix sums then give every
// draw its place, so the commands of a list are in draw-slot order every frame. A list
// ("column") is the opaque bucket, the cut-out bucket, one distance bin of the blended bucket
// (far bins first, so blended surfaces composite back to front), a shadow cascade or a mirror bucket.
const uint BLEND_BINS = 32u;
const uint COL_BLEND = 2u;
const uint COL_SHADOW = COL_BLEND + BLEND_BINS;
const uint COL_MIRROR = COL_SHADOW + CASCADES;
const uint COLS = COL_MIRROR + 5u * MIRROR_PASSES;

// What the culling decided for a draw slot.
// x: bit 0 in the camera view, 1..3 its LOD, 4..5 material bucket, 6..10 blend column (0 unless
//    blended), then four bits per mirror view from bit 11: drawn, LOD.
// y: four bits per shadow cascade: drawn, LOD.
const uint VIS_BUCKET = 3u << 4u;
const uint VIS_CAMERA_LIST = 0x7Fu << 4u;
const uint VIS_ANY_X = 1u | (0x1111u << 11u);

layout(set = 1, binding = 0, std430) buffer Vis { uvec2 vis[]; };
// Per group of 64 draw slots, COLS counts; after the prefix pass, the commands before the
// group within its block of 64 groups.
layout(set = 1, binding = 1, std430) buffer Groups { uint group_n[]; };
// Per block of 64 groups, COLS counts; after the prefix pass, the commands before the block.
layout(set = 1, binding = 2, std430) buffer Blocks { uint block_n[]; };
// First command slot of each column.
layout(set = 1, binding = 3, std430) buffer Columns { uint col_base[]; };
