// Copyright 2017 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Read and write loops adapted from Go 1.27.5 src/internal/poll/fd_unix.go
// and numeric port parsing from src/net/port.go (Copyright 2016 The Go Authors).
// See scheduler/LICENSE and PATENTS. Only the host boundary uses C.
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdio.h>
#include <limits.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
typedef SOCKET Descriptor;
typedef int AddrSize;
#define BAD INVALID_SOCKET
#define socket_error() WSAGetLastError()
#define PENDING WSAEWOULDBLOCK
#define INTERRUPTED WSAEINTR
#define CONNECTING WSAEINPROGRESS
#define close_fd closesocket
static INIT_ONCE once = INIT_ONCE_STATIC_INIT;
static BOOL CALLBACK initialize(PINIT_ONCE init, PVOID param, PVOID *ctx) {
    (void)init; (void)param; (void)ctx;
    WSADATA data;
    return WSAStartup(MAKEWORD(2,2), &data) == 0;
}
static int startup(void) {
    return InitOnceExecuteOnce(&once, initialize, NULL, NULL);
}
static int nonblocking(Descriptor fd) {
    u_long on = 1;
    return ioctlsocket(fd, FIONBIO, &on) == 0;
}
#else
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <poll.h>
typedef int Descriptor;
typedef socklen_t AddrSize;
#define BAD (-1)
#define socket_error() errno
#define PENDING EAGAIN
#define INTERRUPTED EINTR
#define CONNECTING EINPROGRESS
#define close_fd close
static int startup(void) { return 1; }
static int nonblocking(Descriptor fd) {
#ifdef SO_NOSIGPIPE
    int on = 1;
    if (setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on)) return 0;
#endif
    int flags = fcntl(fd, F_GETFL);
    return flags >= 0 && !fcntl(fd, F_SETFD, FD_CLOEXEC) &&
           !fcntl(fd, F_SETFL, flags | O_NONBLOCK);
}
#endif

// Borrowed descriptors mirror the two IR aggregates. A zero socket is inactive.
typedef struct { uint64_t encoded; int64_t rd, wr; } Stream;
typedef struct { unsigned char *data; int64_t len, cap; } Bytes;
extern const char *gown_net_check(const void *context, int64_t deadline);
extern const char *gown_net_eof(void);
extern int32_t gown_net_pause(void);

static const char inactive[] = "inactive TCP handle";
static const char io_error[] = "TCP I/O failed";

static Descriptor descriptor(const Stream *s) {
    return (Descriptor)(s->encoded - 1);
}

static void assign(Stream *s, Descriptor fd) {
    *s = (Stream){(uint64_t)fd + 1, 0, 0};
}

static int parse_address(const Bytes *network, const Bytes *addr, struct sockaddr_in *to, int server) {
    if ((network->len != 3 || memcmp(network->data,"tcp",3)) &&
        (network->len != 4 || memcmp(network->data,"tcp4",4))) return 0;
    if (addr->len < 2 || addr->len > 21) return 0;
    const unsigned char *p = addr->data;
    int colon = 0;
    while (colon < addr->len && p[colon] != ':') colon++;
    if (colon > 15 || colon + 1 >= addr->len) return 0;
    unsigned port = 0;
    for (int i = colon + 1; i < addr->len; ++i) {
        if (p[i] < '0' || p[i] > '9') return 0;
        port = port * 10 + (unsigned)(p[i] - '0');
        if (port > 65535) return 0;
    }
    if (!server && !port) return 0;
    memset(to, 0, sizeof *to);
    to->sin_family = AF_INET;
    to->sin_port = htons((uint16_t)port);
    if (colon == 0 || (colon == 9 && !memcmp(p,"localhost",9))) {
        to->sin_addr.s_addr = htonl(!colon && server ? INADDR_ANY : INADDR_LOOPBACK);
        return 1;
    }
    char ip[16];
    memcpy(ip,p,(size_t)colon);
    ip[colon] = 0;
    return inet_pton(AF_INET,ip,&to->sin_addr) == 1;
}

// Poll only after a nonblocking operation reports would-block. A pooled
// worker suspends this stack for one scheduler tick, leaving the worker free
// to run the peer. Native callers wait in the host readiness primitive.
static const char *wait_ready(Descriptor fd, int writing, const void *ctx, int64_t deadline) {
    for (;;) {
        const char *reason = gown_net_check(ctx, deadline);
        if (reason) return reason;
        int wait_ms = gown_net_pause() ? 0 : 2;
#ifdef _WIN32
        fd_set ready, errors;
        FD_ZERO(&ready);
        FD_ZERO(&errors);
        FD_SET(fd,&ready);
        FD_SET(fd,&errors);
        struct timeval t = {0, wait_ms * 1000};
        int status = select(0,writing ? NULL : &ready,writing ? &ready : NULL,&errors,&t);
#else
        struct pollfd slot = {fd, writing ? POLLOUT : POLLIN, 0};
        int status = poll(&slot,1,wait_ms);
#endif
        if (status > 0) return gown_net_check(ctx, deadline);
        if (status < 0 && socket_error() != INTERRUPTED) return io_error;
    }
}

const char *gown_net_open(Stream *out, const Bytes *network, const Bytes *addr, const void *ctx, int32_t server) {
    const char *error = gown_net_check(ctx,0);
    if (error) return error;
    if (!startup()) return "TCP startup failed";
    struct sockaddr_in to;
    if (!parse_address(network,addr,&to,server)) return "invalid TCP network or address";
    Descriptor fd = socket(AF_INET,SOCK_STREAM,IPPROTO_TCP);
    if (fd == BAD) return "TCP socket failed";
    error = "TCP setup failed";
    if (!nonblocking(fd)) goto fail;
    if (server) {
        error = "TCP listen failed";
        if (bind(fd,(struct sockaddr *)&to,sizeof to) || listen(fd,128)) goto fail;
    } else if (connect(fd,(struct sockaddr *)&to,sizeof to)) {
        int code = socket_error();
        error = "TCP dial failed";
        if (code != PENDING && code != CONNECTING && code != INTERRUPTED) goto fail;
        error = wait_ready(fd,1,ctx,0);
        if (error) goto fail;
        int pending = 0;
        AddrSize size = sizeof pending;
        error = "TCP dial failed";
        if (getsockopt(fd,SOL_SOCKET,SO_ERROR,(char *)&pending,&size) || pending) goto fail;
    }
    assign(out,fd);
    return NULL;
fail:
    close_fd(fd);
    return error;
}

const char *gown_net_accept(Stream *out, const Stream *listener, const void *ctx) {
    if (!listener->encoded) return inactive;
    Descriptor fd = descriptor(listener);
    for (;;) {
        const char *reason = gown_net_check(ctx,listener->rd);
        if (reason) return reason;
        Descriptor peer = accept(fd,NULL,NULL);
        if (peer != BAD) {
            if (!nonblocking(peer)) {
                close_fd(peer);
                return "TCP setup failed";
            }
            assign(out,peer);
            return NULL;
        }
        int code = socket_error();
        if (code == INTERRUPTED) continue;
        if (code != PENDING) return "TCP accept failed";
        reason = wait_ready(fd,0,ctx,listener->rd);
        if (reason) return reason;
    }
}

int64_t gown_net_addr(const Stream *s, char *output) {
    if (!s->encoded) return 0;
    struct sockaddr_in from;
    AddrSize size = sizeof from;
    if (getsockname(descriptor(s),(struct sockaddr *)&from,&size)) return 0;
    uint32_t ip = ntohl(from.sin_addr.s_addr);
    int n = snprintf(output,32,"%u.%u.%u.%u:%u",(unsigned)(ip>>24),
        (unsigned)((ip>>16)&255),(unsigned)((ip>>8)&255),(unsigned)(ip&255),
        (unsigned)ntohs(from.sin_port));
    return n > 0 && n < 32 ? n : 0;
}

// Recover the completed prefix on every failure. A read delivers the
// first available span. A write drains the requested span unless stopped.
const char *gown_net_io(const Stream *s, Bytes *buf, int32_t writing, const void *ctx, int64_t *used) {
    *used = 0;
    if (!s->encoded) return inactive;
    Descriptor fd = descriptor(s);
    int64_t deadline = writing ? s->wr : s->rd;
    while (*used < buf->len) {
        const char *reason = gown_net_check(ctx,deadline);
        if (reason) return reason;
        int64_t left = buf->len - *used;
        int chunk = left > 65536 ? 65536 : (int)left;
        char *p = (char *)buf->data + *used;
        int flags = 0;
#ifdef MSG_NOSIGNAL
        flags = MSG_NOSIGNAL;
#endif
        int n = writing ? (int)send(fd,p,chunk,flags) : (int)recv(fd,p,chunk,0);
        if (n > 0) {
            *used += n;
            if (!writing) break;
            continue;
        }
        if (!n) return writing ? io_error : gown_net_eof();
        int code = socket_error();
        if (code == INTERRUPTED) continue;
        if (code != PENDING) return io_error;
        reason = wait_ready(fd,writing,ctx,deadline);
        if (reason) return reason;
    }
    return NULL;
}

const char *gown_net_close(uint64_t encoded) {
    if (!encoded) return inactive;
    return close_fd((Descriptor)(encoded-1)) ? "TCP close failed" : NULL;
}
