/* Guarded calls into the game and guarded walks of its tables: a fault in game code or game memory
 * comes back as a code instead of ending the process. Rust cannot catch Windows structured
 * exceptions, so these few functions are C (MSVC __try). No Rust frames sit between __try and the
 * fault.
 *
 * The two walks (the story's map icons, the missions table) are adapted from VI:MP's
 * client/freeroam.h (GPL-3.0). Layouts of build 1.0.2.1 only: the caller checks the build and the
 * bytes of the sites first. */
#include <windows.h>
#include <stdint.h>
#include <intrin.h>
#include <math.h>
#include <string.h>

typedef uint64_t (*larp_online_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);

static int caught(unsigned long code, int *out) {
    *out = (int)code;
    return EXCEPTION_EXECUTE_HANDLER;
}

/* Calls a game function that takes at most six integer or pointer arguments (extra ones are
 * ignored by the callee under the x64 convention). 0, or the exception code. */
int larp_online_call(void *fn, const uint64_t *a, uint64_t *out) {
    int code = 0;
    __try {
        *out = ((larp_online_fn)fn)(a[0], a[1], a[2], a[3], a[4], a[5]);
    } __except (caught(GetExceptionCode(), &code)) {
        *out = 0;
    }
    return code;
}

typedef uint64_t (*larp_online_fn10)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                     uint64_t, uint64_t);

/* `larp_online_call` for a function of at most ten. */
int larp_online_call10(void *fn, const uint64_t *a, uint64_t *out) {
    int code = 0;
    __try {
        *out = ((larp_online_fn10)fn)(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9]);
    } __except (caught(GetExceptionCode(), &code)) {
        *out = 0;
    }
    return code;
}

/* The parts of the map of some models around a place, by the query the game's own hiding of a model
 * runs, with its arguments. A part is read as the game's own callback reads it. */
struct larp_online_machines {
    const uint64_t *models;
    int models_n;
    float (*out)[3];
    int max, n;
};

static uint8_t larp_online_machine(const uint8_t *part, struct larp_online_machines *m) {
    if (!part || m->n == m->max) return 1;
    const uint8_t *info = *(const uint8_t *const *)(part + 0x20);
    if (!info) return 1;
    uint64_t model = *(const uint64_t *)(info + 0x60);
    for (int i = 0; i < m->models_n; i++) {
        if (model != m->models[i]) continue;
        const uint8_t *at = *(const uint8_t *const *)(part + 0x38);
        at = at ? at + 0x90 : *(const uint8_t *const *)(part + 0xF0);
        if (at) {
            memcpy(m->out[m->n++], at, 12);
        }
        break;
    }
    return 1;
}

typedef uint64_t (*larp_online_query_fn)(void *shape, uint8_t (*seen)(const uint8_t *, struct larp_online_machines *),
                                         struct larp_online_machines *, uint32_t, void *table, uint32_t, uint32_t, uint32_t,
                                         uint32_t);

/* How many were written to `out`, or -1 when the game faulted. */
int larp_online_find(void *query, void *table, const float *around, float r, const uint64_t *models, int models_n,
                     float (*out)[3], int max) {
    __declspec(align(16)) struct {
        float box[3][4];
        uint64_t rest[8];
    } shape = {0};
    for (int i = 0; i < 3; i++) {
        shape.box[0][i] = around[i] - r;
        shape.box[1][i] = around[i] + r;
        shape.box[2][i] = around[i];
    }
    shape.box[2][3] = r;
    shape.rest[7] = 0x100000000ull;
    struct larp_online_machines m = {models, models_n, out, max, 0};
    int code = 0;
    __try {
        ((larp_online_query_fn)query)(&shape, larp_online_machine, &m, 0x1012, table, 3, 3, 2, 0x20);
    } __except (caught(GetExceptionCode(), &code)) {
        return -1;
    }
    return m.n;
}

typedef void (*larp_online_float_fn)(uint64_t, uint32_t, float);

/* A game function of a pointer, an int and a float. 0, or the exception code. */
int larp_online_call_f32(void *fn, uint64_t a, uint32_t b, float c) {
    int code = 0;
    __try {
        ((larp_online_float_fn)fn)(a, b, c);
    } __except (caught(GetExceptionCode(), &code)) {
    }
    return code;
}

/* 0, or the exception code. */
int larp_online_write_f32(float *at, float v) {
    int code = 0;
    __try {
        *(volatile float *)at = v;
    } __except (caught(GetExceptionCode(), &code)) {
    }
    return code;
}

/* 0, or the exception code. */
int larp_online_write_u32(uint32_t *at, uint32_t v) {
    int code = 0;
    __try {
        *(volatile uint32_t *)at = v;
    } __except (caught(GetExceptionCode(), &code)) {
    }
    return code;
}

/* The same for eight bytes at once. */
int larp_online_write_u64(uint64_t *at, uint64_t v) {
    int code = 0;
    __try {
        *(volatile uint64_t *)at = v;
    } __except (caught(GetExceptionCode(), &code)) {
    }
    return code;
}

/* `n` bytes of the game's own, replaced. 0, or the exception code. */
int larp_online_solo_write(void *at, const void *from, int n) {
    int code = 0;
    __try {
        memcpy(at, from, (size_t)n);
    } __except (caught(GetExceptionCode(), &code)) {
    }
    return code;
}

#define BLIP_SIZE 336u
#define STYLE_MISSION 0x63B83205u
#define STYLE_TIMED 0x50A12A3Au
#define MODIFIER_MISSION 0x847B687Au
#define MODIFIER_HIDDEN 0xB946AEF0u

/* The ids of the story's map icons that are not hidden yet, at most `max`. -1: not readable. */
int larp_online_story_blips(uintptr_t pool_at, uint32_t *ids, int max) {
    int n = 0;
    __try {
        uintptr_t pool = *(uintptr_t *)pool_at;
        uintptr_t storage;
        uint32_t size, capacity, i, k;
        MEMORY_BASIC_INFORMATION mem;
        uintptr_t committed;
        if (!pool) return 0; /* before the map is up */
        storage = *(uintptr_t *)pool;
        size = *(uint32_t *)(pool + 8);
        capacity = *(uint32_t *)(pool + 12);
        if (!storage || size != BLIP_SIZE || !capacity || capacity > 65536) return -1;
        if (!VirtualQuery((const void *)storage, &mem, sizeof mem) || mem.State != MEM_COMMIT) return -1;
        committed = ((uintptr_t)mem.BaseAddress + mem.RegionSize - storage) / size;
        if (committed < capacity) capacity = (uint32_t)committed;
        for (i = 0; i < capacity && n < max; ++i) {
            uintptr_t b = storage + (uintptr_t)i * size;
            uint32_t id = *(uint32_t *)(b + 320), type, styles;
            const uint32_t *style;
            int story, hidden = 0;
            if (!id || (id >> 8) != i || *(uint8_t *)(b + 330)) continue;
            styles = *(uint32_t *)(b + 68);
            style = *(const uint32_t **)(b + 72);
            type = *(uint32_t *)(b + 136);
            story = type == STYLE_MISSION || type == STYLE_TIMED;
            for (k = 0; style && k < styles && k < 16; ++k) {
                story = story || style[k] == MODIFIER_MISSION;
                hidden = hidden || style[k] == MODIFIER_HIDDEN;
            }
            if (story && !hidden) ids[n++] = id;
        }
        return n;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

#define PLACE_GROUP 0xD10u
#define PLACE 0xD0u
#define CATEGORY_MISSIONS 0xBD255B9Fu
#define CATEGORY_SIDE_JOBS 0x86E92294u

/* Takes the missions and side jobs off the map and its lists. How many, or -1: not readable. */
int larp_online_missions_off(uintptr_t size_at, uintptr_t groups_at) {
    int off = 0;
    __try {
        uint32_t size = *(uint32_t *)size_at, i, k;
        uintptr_t groups = *(uintptr_t *)groups_at;
        if (!size || !groups) return 0; /* before the game fills it */
        if (size > 65536 || (size & (size - 1))) return -1;
        for (i = 0; i < size; ++i) {
            uintptr_t group = groups + (uintptr_t)i * PLACE_GROUP;
            for (k = 0; k < 16; ++k) {
                uintptr_t place = group + 16 + k * PLACE, category;
                volatile long *flags = (volatile long *)(place + 0x18);
                int depth;
                if (*(uint8_t *)(group + k) & 0x80) continue;
                if (!(*flags & 1)) continue;
                category = *(uintptr_t *)(place + 0x10);
                for (depth = 0; category && depth < 12; ++depth) {
                    uint32_t name = *(uint32_t *)category;
                    if (name == CATEGORY_MISSIONS || name == CATEGORY_SIDE_JOBS) {
                        _InterlockedAnd(flags, ~1L);
                        ++off;
                        break;
                    }
                    category = *(uintptr_t *)(category + 8);
                }
            }
        }
        return off;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

struct larp_online_place {
    uint32_t name, category, flags, story;
};

/* Every place of the map, at most `max`: its name, its category, its flags, and whether it is one
 * of the missions or side jobs. How many, or -1: not readable. */
int larp_online_places(uintptr_t size_at, uintptr_t groups_at, struct larp_online_place *out, int max) {
    int n = 0;
    __try {
        uint32_t size = *(uint32_t *)size_at, i, k;
        uintptr_t groups = *(uintptr_t *)groups_at;
        if (!size || !groups) return 0;
        if (size > 65536 || (size & (size - 1))) return -1;
        for (i = 0; i < size; ++i) {
            uintptr_t group = groups + (uintptr_t)i * PLACE_GROUP;
            for (k = 0; k < 16 && n < max; ++k) {
                uintptr_t place = group + 16 + k * PLACE, category;
                struct larp_online_place *p = &out[n];
                int depth;
                if (*(uint8_t *)(group + k) & 0x80) continue;
                p->name = *(uint32_t *)place;
                p->flags = *(uint32_t *)(place + 0x18);
                category = *(uintptr_t *)(place + 0x10);
                p->category = category ? *(uint32_t *)category : 0;
                p->story = 0;
                for (depth = 0; category && depth < 12; ++depth) {
                    uint32_t name = *(uint32_t *)category;
                    if (name == CATEGORY_MISSIONS || name == CATEGORY_SIDE_JOBS) p->story = 1;
                    category = *(uintptr_t *)(category + 8);
                }
                ++n;
            }
        }
        return n;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* Where the icons the map shows now are: x, y pairs, at most `max` of them. -1: not readable. */
int larp_online_icon_spots(uintptr_t pool_at, float *xy, int max) {
    int n = 0;
    __try {
        uintptr_t pool = *(uintptr_t *)pool_at;
        uintptr_t storage, committed;
        uint32_t size, capacity, i, k;
        MEMORY_BASIC_INFORMATION mem;
        if (!pool) return 0;
        storage = *(uintptr_t *)pool;
        size = *(uint32_t *)(pool + 8);
        capacity = *(uint32_t *)(pool + 12);
        if (!storage || size != BLIP_SIZE || !capacity || capacity > 65536) return -1;
        if (!VirtualQuery((const void *)storage, &mem, sizeof mem) || mem.State != MEM_COMMIT) return -1;
        committed = ((uintptr_t)mem.BaseAddress + mem.RegionSize - storage) / size;
        if (committed < capacity) capacity = (uint32_t)committed;
        for (i = 0; i < capacity && n < max; ++i) {
            uintptr_t b = storage + (uintptr_t)i * size;
            uint32_t id = *(uint32_t *)(b + 320), styles;
            const uint32_t *style;
            int hidden = 0;
            if (!id || (id >> 8) != i || *(uint8_t *)(b + 330)) continue;
            styles = *(uint32_t *)(b + 68);
            style = *(const uint32_t **)(b + 72);
            for (k = 0; style && k < styles && k < 16; ++k) hidden = hidden || style[k] == MODIFIER_HIDDEN;
            if (hidden) continue;
            xy[n * 2] = *(float *)(b + 0xD0);
            xy[n * 2 + 1] = *(float *)(b + 0xD4);
            ++n;
        }
        return n;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* How the map shows the icon `id`: its own style, its sprite, how it is shown, how many styles were
 * put on it and up to 4 of them. 0: there is none. -1: not readable. */
int larp_online_icon_is(uintptr_t pool_at, uint32_t id, uint32_t out[8]) {
    __try {
        uintptr_t pool = *(uintptr_t *)pool_at;
        uintptr_t storage, b, sprite;
        uint32_t k;
        const uint32_t *style;
        MEMORY_BASIC_INFORMATION mem;
        if (!pool) return 0;
        storage = *(uintptr_t *)pool;
        if (!storage || *(uint32_t *)(pool + 8) != BLIP_SIZE || (id >> 8) >= *(uint32_t *)(pool + 12)) return -1;
        b = storage + (uintptr_t)(id >> 8) * BLIP_SIZE;
        if (!VirtualQuery((const void *)b, &mem, sizeof mem) || mem.State != MEM_COMMIT) return -1;
        if (*(uint32_t *)(b + 320) != id) return 0;
        sprite = *(uintptr_t *)(b + 0x128);
        out[0] = *(uint32_t *)(b + 0x88);
        out[1] = sprite ? *(uint32_t *)(sprite + 8) : 0;
        out[2] = *(uint32_t *)(b + 0x8C);
        out[3] = *(uint32_t *)(b + 68);
        style = *(const uint32_t **)(b + 72);
        for (k = 0; k < 4; ++k) out[4 + k] = style && k < out[3] ? style[k] : 0;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* The record of the icon `id`, 0 when there is none. The callers guard it. */
static uintptr_t larp_online_icon_at(uintptr_t pool_at, uint32_t id) {
    uintptr_t pool = *(uintptr_t *)pool_at, storage, b;
    MEMORY_BASIC_INFORMATION mem;
    if (!pool || !id) return 0;
    storage = *(uintptr_t *)pool;
    if (!storage || *(uint32_t *)(pool + 8) != BLIP_SIZE || (id >> 8) >= *(uint32_t *)(pool + 12)) return 0;
    b = storage + (uintptr_t)(id >> 8) * BLIP_SIZE;
    if (!VirtualQuery((const void *)b, &mem, sizeof mem) || mem.State != MEM_COMMIT) return 0;
    return *(uint32_t *)(b + 320) == id && !*(uint8_t *)(b + 330) ? b : 0;
}

/* Gives an icon `times` the size the game works out for its picture, and the colours of its picture
 * and of its pin. 1: it has them. 0: the game has work left on it. -1: there is none. -2: not
 * readable. The sizes are worked out as the game's own setter does: VI:MP (`client/blip_scale.h`,
 * GPL-3.0). */
int larp_online_icon_dress(uintptr_t pool_at, uintptr_t sizes_at, uint32_t id, float times, const uint32_t *paint) {
    __try {
        const float *wanted = (const float *)sizes_at;
        uintptr_t b = larp_online_icon_at(pool_at, id), picture;
        float most, a, c;
        if (!b) return -1;
        if (!(times >= 0.1f && times <= 4.0f)) return -2;
        picture = *(uintptr_t *)(b + 0xE0);
        if (!picture || *(uint8_t *)(b + 0x14B)) return 0;
        most = *(float *)(picture + 0x20);
        if (*(float *)(picture + 0x24) > most) most = *(float *)(picture + 0x24);
        if (!(most > 0.0f && most < 65536.0f)) return -2;
        a = wanted[0] / most < wanted[1] ? wanted[0] / most : wanted[1];
        c = wanted[2] / most < wanted[3] ? wanted[2] / most : wanted[3];
        if (!(a > 0.0f && a < 64.0f && c > 0.0f && c < 64.0f)) return -2;
        *(volatile float *)(b + 0xE8) = a * times;
        *(volatile float *)(b + 0xEC) = c * times;
        *(volatile uint32_t *)(b + 0xF0) = paint[0];
        *(volatile uint32_t *)(b + 0xF4) = paint[1];
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -2;
    }
}

/* Adds `key` to the names of styles of an icon, or takes it off; the first one is the icon's own and
 * stays. 1: as asked. 2: there is no room, and *keys_at is where the game makes some. -1: there is no
 * such icon. -2: not readable. After VI:MP (`client/blip_legend.h`, GPL-3.0). */
int larp_online_icon_key(uintptr_t pool_at, uint32_t id, uint32_t key, int on, uint64_t *keys_at) {
    __try {
        uintptr_t b = larp_online_icon_at(pool_at, id);
        uint32_t room, n, i, *keys;
        if (!b) return -1;
        room = *(uint32_t *)(b + 0x40);
        n = *(uint32_t *)(b + 0x44);
        keys = *(uint32_t **)(b + 0x48);
        if (!n || n > room || room > 4092 || !keys) return -2;
        for (i = 1; i < n && keys[i] != key; ++i) {
        }
        if (on && i == n) {
            if (n == room) {
                *keys_at = b + 0x40;
                return 2;
            }
            keys[n] = key;
            *(uint32_t *)(b + 0x44) = n + 1;
        } else if (!on && i < n) {
            memmove(keys + i, keys + i + 1, (size_t)(n - i - 1) * 4);
            *(uint32_t *)(b + 0x44) = n - 1;
        }
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -2;
    }
}

/* Whether the icon `id` is in one of the map's lists. -1: not readable. After VI:MP (the same). */
int larp_online_listed(uintptr_t registry_at, int list, uint32_t id, uint64_t *out) {
    __try {
        uintptr_t registry = *(uintptr_t *)registry_at, groups;
        uint32_t size, i, k, n;
        if (!registry || *(uint8_t *)(registry + 0x30)) return -1;
        *out = registry;
        size = *(uint32_t *)registry;
        groups = *(uintptr_t *)(registry + 8);
        if (!size) return 0;
        if (size > 4096 || (size & (size - 1)) || !groups) return -1;
        for (i = 0; i < size; ++i) {
            uintptr_t group = groups + (uintptr_t)i * 0x190;
            for (k = 0; k < 16; ++k) {
                uintptr_t e = group + 0x10 + k * 0x18;
                const uint32_t *ids;
                if (*(uint8_t *)(group + k) & 0x80 || *(int *)e != list) continue;
                n = *(uint32_t *)(e + 12);
                ids = *(const uint32_t **)(e + 16);
                if (n > *(uint32_t *)(e + 8) || n > 65536 || (n && !ids)) return -1;
                while (n) if (ids[--n] == id) return 1;
                return 0;
            }
        }
        return 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* ---- the bones of a body (pose/title.rs) ----
 *
 * A skeleton: +0x00 its bones, each a turn, a place and a size of four floats, first each under its
 * parent, then (one more and) each in the body's space; +0x18 -> +0x40 the parents of the bones its
 * model shares, +0x1D0 how many those are, +0x1D8 how many in all. The pose data it is built from:
 * per bone 12 bytes of a map, the offsets of its place, turn and size in words, the top bit where
 * there is no room for one; all ones in the data is no value. The layouts are FasterMP's
 * (mods/sixm/src/pose.rs, GPL-3.0). */

struct larp_online_turn {
    uint32_t bone;
    float q[4];
};
struct larp_online_spot {
    uint32_t bone;
    float at[3];
};
struct larp_online_pose {
    uint64_t skeleton;
    uint32_t shared, turns, spots;
    float weight;
    struct larp_online_turn turn[320];
    struct larp_online_spot spot[8];
};

#define NO_ROOM 0x8000u
/* A bone an animation moves: from this many steps on (title.rs); 0xFF is not known yet. */
#define ANIMATED 60
#define MOVED(is) ((is) >= ANIMATED && (is) != 0xFF)

static int larp_online_bones_of(uintptr_t skeleton, uintptr_t *bones, uint32_t *shared, uint32_t *all) {
    *bones = *(const uintptr_t *)skeleton;
    *shared = *(const uint32_t *)(skeleton + 0x1D0);
    *all = *(const uint32_t *)(skeleton + 0x1D8);
    return *bones && *shared <= *all && *all < 4096;
}

/* The shared bones in the body's space (12 floats each) and their parents (-1: none). How many, 0
 * when there are none or more than `max`, -1 when it cannot be read. */
int larp_online_pose_read(uintptr_t skeleton, float *out, int16_t *parents, uint32_t max) {
    __try {
        uintptr_t bones;
        uint32_t shared, all, i;
        const int16_t *up;
        if (!larp_online_bones_of(skeleton, &bones, &shared, &all) || shared > max) return 0;
        up = *(const int16_t *const *)(*(const uintptr_t *)(skeleton + 0x18) + 0x40);
        memcpy(out, (const void *)(bones + 48 * ((uintptr_t)all + 1)), (size_t)shared * 48);
        for (i = 0; i < shared; ++i) parents[i] = up[i] >= 0 && up[i] < (int)i ? up[i] : -1;
        return (int)shared;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* The skeleton, the pose data and the map of a job that works out the muscles. 1, 0: it has none,
 * -1: not readable. */
int larp_online_pose_job(uintptr_t job, uint64_t *out) {
    __try {
        uintptr_t frame = *(const uintptr_t *)(job + 0x28);
        uintptr_t creature = *(const uintptr_t *)(job + 0x40);
        uintptr_t map = *(const uintptr_t *)(job + 0x48);
        if (!frame || !creature || !map) return 0;
        out[0] = *(const uintptr_t *)(creature + 0x40);
        out[1] = frame;
        out[2] = *(const uintptr_t *)map;
        if (!out[0] || !out[2]) return 0;
        out[2] += 0x20;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* Which of the shared bones have a turn in the pose data. 1, 0: not a skeleton of so many, -1. */
int larp_online_pose_set(uintptr_t skeleton, uintptr_t frame, uintptr_t map, uint32_t shared, uint64_t *bits) {
    __try {
        uintptr_t bones;
        uint32_t has, all, i;
        if (!larp_online_bones_of(skeleton, &bones, &has, &all) || has != shared) return 0;
        for (i = 0; i < shared; ++i) {
            uint16_t at = ((const uint16_t *)(map + 12 * (uintptr_t)i))[1];
            if (!(at & NO_ROOM) && *(const uint32_t *)(frame + 4 * (uintptr_t)at) != 0xFFFFFFFFu)
                bits[i / 64] |= 1ull << (i % 64);
        }
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}

/* `p` into the pose data: the turns and places of the bones an animation moves here too (`known`: a
 * byte per shared bone, ANIMATED for those). A bone the game works out itself is left alone. How
 * many were written, or -1. */
int larp_online_pose_write(uintptr_t skeleton, uintptr_t frame, uintptr_t map, const struct larp_online_pose *p,
                           const volatile uint8_t *known) {
    int n = 0;
    __try {
        uintptr_t bones;
        uint32_t shared, all, i, k;
        if (!larp_online_bones_of(skeleton, &bones, &shared, &all) || shared != p->shared) return 0;
        for (i = 0; i < p->turns; ++i) {
            const struct larp_online_turn *t = &p->turn[i];
            uint8_t is;
            uint16_t at;
            float *to, q[4];
            if (t->bone >= shared) continue;
            is = known[t->bone];
            if (!MOVED(is) && !(t->bone < 4 && is == 0xFF)) continue;
            at = ((const uint16_t *)(map + 12 * (uintptr_t)t->bone))[1];
            if (at & NO_ROOM) continue;
            to = (float *)(frame + 4 * (uintptr_t)at);
            if (p->weight < 1.0f) {
                float dot = 0, size = 0, w = p->weight, inv;
                for (k = 0; k < 4; ++k) {
                    size += to[k] * to[k];
                    dot += to[k] * t->q[k];
                }
                if (!(size > 0.8f && size < 1.2f)) continue;
                if (dot < 0) w = -w;
                size = 0;
                for (k = 0; k < 4; ++k) {
                    q[k] = to[k] * (1.0f - p->weight) + t->q[k] * w;
                    size += q[k] * q[k];
                }
                if (!(size > 0.001f)) continue;
                inv = 1.0f / sqrtf(size);
                for (k = 0; k < 4; ++k) q[k] *= inv;
                memcpy(to, q, 16);
            } else {
                memcpy(to, t->q, 16);
            }
            ++n;
        }
        for (i = 0; i < p->spots; ++i) {
            const struct larp_online_spot *s = &p->spot[i];
            uint8_t is;
            uint16_t at;
            float *to, off = 0, own = 0, v[4] = {0};
            if (s->bone >= shared) continue;
            is = known[s->bone];
            if (!MOVED(is) && !(s->bone < 4 && is == 0xFF)) continue;
            at = ((const uint16_t *)(map + 12 * (uintptr_t)s->bone))[0];
            if (at & NO_ROOM) continue;
            to = (float *)(frame + 4 * (uintptr_t)at);
            for (k = 0; k < 3; ++k) {
                float d = s->bone < 2 ? s->at[k] : s->at[k] - to[k];
                off += d * d;
                own += to[k] * to[k];
            }
            /* The body's own proportions stay: a part moves by little, the whole within reach. */
            if (s->bone < 2) {
                if (!(off <= 1.6f * 1.6f)) continue;
            } else if (!(off <= own * 0.0225f || off <= 0.000025f)) {
                continue;
            }
            if (p->weight < 1.0f && !(own < 100.0f)) continue;
            for (k = 0; k < 3; ++k) v[k] = p->weight < 1.0f ? to[k] + (s->at[k] - to[k]) * p->weight : s->at[k];
            memcpy(to, v, 16);
            ++n;
        }
        return n;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}
