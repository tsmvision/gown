#include <stdint.h>

struct Pair {
    int64_t first;
    int64_t second;
};

extern int64_t update(struct Pair *pair, int64_t (*callback)(int64_t));

static unsigned calls;

static int64_t twice(int64_t value) {
    ++calls;
    return value * 2;
}

int main(void) {
    struct Pair pair = {19, 2};
    int64_t result = update(&pair, twice);
    return !(result == 42 && pair.first == 19 && pair.second == 42 && calls == 1);
}
