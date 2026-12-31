// Inject the native failure in the standard stream adapter without
// changing a file, installing an ACL or depending on the runner identity.
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#endif

FILE *probe_open(const char *path, const char *mode) {
    (void)mode;
    int reason = EACCES;
    if (!strcmp(path, "collision") || !strcmp(path, "exists")) reason = EEXIST;
    if (!strcmp(path, "missing") || !strcmp(path, "path")) reason = ENOENT;
#ifdef _WIN32
    unsigned long raw = ERROR_ACCESS_DENIED;
    if (!strcmp(path, "permission")) raw = 0;
    if (!strcmp(path, "collision")) raw = ERROR_FILE_EXISTS;
    if (!strcmp(path, "exists")) raw = ERROR_ALREADY_EXISTS;
    if (!strcmp(path, "missing")) raw = ERROR_FILE_NOT_FOUND;
    if (!strcmp(path, "path")) raw = ERROR_PATH_NOT_FOUND;
    if (!strcmp(path, "other")) raw = ERROR_SHARING_VIOLATION;
    _set_doserrno(raw);
#else
    if (!strcmp(path, "permission")) reason = EPERM;
    if (!strcmp(path, "other")) reason = EIO;
#endif
    errno = reason;
    return NULL;
}
