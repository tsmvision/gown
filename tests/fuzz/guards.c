// LLVM instruments only the compiler library. The runner uses one thread
// and one candidate per process, so each guard reports its ID at most once.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

void __sanitizer_cov_trace_pc_guard_init(uint32_t *start, uint32_t *stop) {
    static uint32_t next_id;
    if (start == stop || *start) return;
    for (uint32_t *p = start; p < stop; ++p) *p = ++next_id;
}

void __sanitizer_cov_trace_pc_guard(uint32_t *guard) {
    if (*guard) {
        uint32_t id = *guard;
        *guard = 0;
        if (fwrite(&id, sizeof id, 1, stdout) != 1) abort();
    }
}
