#include "nested_layout.h"
#include <assert.h>
#include <stddef.h>
#include <stdio.h>

int main(void) {
    struct gown_r1_Frame frame = {1, {2, 41}, 3};
    int64_t values[7] = {0};
    gown_layout(&frame, &values);
    const size_t offsets[] = {
        sizeof(frame), _Alignof(struct gown_r1_Frame),
        offsetof(struct gown_r1_Frame, field_Head),
        offsetof(struct gown_r1_Frame, field_Tail),
        sizeof(frame.field_Head), _Alignof(uint16_t),
        offsetof(struct gown_r0_Header, field_Code)
    };
    for (size_t i = 0; i < 7; ++i)
        assert((size_t)values[i] == offsets[i]);
    assert(frame.field_Ready == 1 && frame.field_Tail == 3);
    assert(frame.field_Head.field_Tag == 2 && frame.field_Head.field_Code == 42);
    puts("nested native layout verified");
    return 0;
}
