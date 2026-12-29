/* Instrument native calls to observe cleanup order without exposing handles to Gown. */
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

struct Stream {
    FILE *file;
    char name[128];
    int reads;
};

static struct Stream streams[4];

/* The record fixture owns all active streams when its cleanup method runs. */
void probe_drop(int64_t expected) {
    int64_t active = 0;
    for (int i = 0; i < 4; i++) active += streams[i].file != NULL;
    assert(active == expected);
    printf("drop %" PRId64 "\n", active);
}

static struct Stream *find(FILE *file) {
    for (int i = 0; i < 4; i++) {
        if (streams[i].file == file) return &streams[i];
    }
    assert(0 && "operation on inactive stream");
    return NULL;
}

FILE *probe_fopen(const char *path, const char *mode) {
    FILE *f = fopen(path, mode);
    if (f) {
        struct Stream *slot = find(NULL);
        assert(strlen(path) < sizeof slot->name);
        *slot = (struct Stream){.file = f};
        strcpy(slot->name, path);
    }
    return f;
}

int probe_fgetc(FILE *f) {
    assert(f);
    struct Stream *slot = find(f);
    slot->reads++;
    return fgetc(f);
}

int probe_fclose(FILE *f) {
    assert(f);
    struct Stream *slot = find(f);
    printf("close %s %d\n", slot->name, slot->reads);
    slot->file = NULL;
    int result = fclose(f);
    return strcmp(slot->name, "fail-close") == 0 ? EOF : result;
}
