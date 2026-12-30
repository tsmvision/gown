#include <assert.h>
#include <stdint.h>

uint32_t replace_word(uint32_t *, uint32_t, uint32_t);
int64_t replace_signed(int64_t *, uint32_t, int64_t);

int main(void) {
    const uint32_t flags[] = {0, 1, UINT32_MAX};
    const uint32_t words[] = {0, UINT32_C(2147483648), UINT32_MAX};
    const int64_t values[] = {INT64_MIN, -INT64_C(4294967297), 0, INT64_MAX};
    for (unsigned f = 0; f < sizeof flags / sizeof flags[0]; ++f) {
        for (unsigned i = 0; i < sizeof words / sizeof words[0]; ++i) {
            for (unsigned j = 0; j < sizeof words / sizeof words[0]; ++j) {
                uint32_t slots[] = {11, words[i], 13};
                int write = flags[f] && words[i] != words[j];
                uint32_t result = replace_word(&slots[1], flags[f], words[j]);
                assert(result == (write ? words[i] : 0));
                assert(slots[1] == (write ? words[j] : words[i]));
                assert(slots[0] == 11 && slots[2] == 13);
            }
        }
        for (unsigned i = 0; i < sizeof values / sizeof values[0]; ++i) {
            for (unsigned j = 0; j < sizeof values / sizeof values[0]; ++j) {
                int64_t slots[] = {17, values[i], 19};
                int write = flags[f] && values[i] != values[j];
                int64_t result = replace_signed(&slots[1], flags[f], values[j]);
                assert(result == (write ? values[i] : 0));
                assert(slots[1] == (write ? values[j] : values[i]));
                assert(slots[0] == 17 && slots[2] == 19);
            }
        }
    }
    return 0;
}
