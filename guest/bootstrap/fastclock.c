// SPDX-License-Identifier: MIT OR Apache-2.0
// fastclock.so - runs one program's clocks and timed waits FASTCLOCK times
// faster. The install guest preloads it into the firmware's Updater, which
// paces its progress screen to a fixed time estimate and reports success only
// once the estimate has run out.
//
//   LD_PRELOAD=/usr/lib/fastclock.so FASTCLOCK=10 FASTCLOCK_ONLY=Updater cmd
//
// Only the program named by FASTCLOCK_ONLY is affected; the commands it starts
// inherit the preload and run at normal speed. Each clock runs from its value
// at program start: fake = start + (real - start) * FASTCLOCK. Relative
// timeouts are divided by FASTCLOCK, absolute ones are mapped back to real
// time. A wait on a clock whose id the call does not give (a condition
// variable, a timerfd) is taken as CLOCK_REALTIME when its seconds exceed
// 10^9, and as CLOCK_MONOTONIC otherwise.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/select.h>
#include <sys/time.h>
#include <sys/timerfd.h>
#include <time.h>
#include <unistd.h>

#define NSEC 1000000000LL
#define CLOCKS 8
// A CLOCK_REALTIME value (seconds since 1970) dwarfs any CLOCK_MONOTONIC
// uptime, so this threshold tells an unlabelled wait's clock apart.
#define REALTIME_MIN_SEC 1000000000LL

static int64_t factor = 1;
static int64_t start[CLOCKS];

#define REAL(name) \
    static __typeof__(&name) real_##name; \
    if (!real_##name) real_##name = (__typeof__(&name))dlsym(RTLD_NEXT, #name)

static int64_t to_ns(const struct timespec *t) { return t->tv_sec * NSEC + t->tv_nsec; }

static struct timespec from_ns(int64_t n)
{
    struct timespec t = { n / NSEC, n % NSEC };
    if (t.tv_nsec < 0) { t.tv_nsec += NSEC; t.tv_sec--; }
    return t;
}

// The clocks that tell time; the CPU-time clocks are left alone.
static int scaled(clockid_t c)
{
    return factor > 1 && c >= 0 && c < CLOCKS && c != CLOCK_PROCESS_CPUTIME_ID &&
           c != CLOCK_THREAD_CPUTIME_ID;
}

static int64_t fake(clockid_t c, int64_t real) { return start[c] + (real - start[c]) * factor; }
static int64_t unfake(clockid_t c, int64_t f) { return start[c] + (f - start[c]) / factor; }

static clockid_t guess_clock(const struct timespec *t)
{
    return t->tv_sec > REALTIME_MIN_SEC ? CLOCK_REALTIME : CLOCK_MONOTONIC;
}

static struct timespec shorter(const struct timespec *t) { return from_ns(to_ns(t) / factor); }

static int shorter_ms(int ms) { return ms > 0 ? (int)((ms + factor - 1) / factor) : ms; }

__attribute__((constructor)) static void init(void)
{
    const char *only = getenv("FASTCLOCK_ONLY");
    const char *f = getenv("FASTCLOCK");
    if (!f || (only && strcmp(only, program_invocation_short_name) != 0)) return;
    int64_t n = atoll(f);
    if (n <= 1) return;
    REAL(clock_gettime);
    for (clockid_t c = 0; c < CLOCKS; c++) {
        struct timespec t;
        if (real_clock_gettime(c, &t) == 0) start[c] = to_ns(&t);
    }
    factor = n;
}

int clock_gettime(clockid_t c, struct timespec *tp)
{
    REAL(clock_gettime);
    int r = real_clock_gettime(c, tp);
    if (r == 0 && scaled(c)) *tp = from_ns(fake(c, to_ns(tp)));
    return r;
}

int gettimeofday(struct timeval *restrict tv, void *restrict tz)
{
    REAL(gettimeofday);
    int r = real_gettimeofday(tv, tz);
    if (r == 0 && factor > 1) {
        int64_t n = fake(CLOCK_REALTIME, (tv->tv_sec * 1000000LL + tv->tv_usec) * 1000);
        tv->tv_sec = n / NSEC;
        tv->tv_usec = (n % NSEC) / 1000;
    }
    return r;
}

time_t time(time_t *out)
{
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    if (out) *out = t.tv_sec;
    return t.tv_sec;
}

// An interrupted sleep reports what is left in program time, so a caller that
// passes the remainder to the next sleep waits the right amount.
static void longer_rest(struct timespec *rem, const struct timespec *left)
{
    if (rem) *rem = from_ns(to_ns(left) * factor);
}

int nanosleep(const struct timespec *req, struct timespec *rem)
{
    REAL(nanosleep);
    if (factor <= 1) return real_nanosleep(req, rem);
    struct timespec t = shorter(req), left = { 0, 0 };
    int r = real_nanosleep(&t, &left);
    if (r != 0) longer_rest(rem, &left);
    return r;
}

int clock_nanosleep(clockid_t c, int flags, const struct timespec *req, struct timespec *rem)
{
    REAL(clock_nanosleep);
    if (!scaled(c)) return real_clock_nanosleep(c, flags, req, rem);
    if (flags & TIMER_ABSTIME) {
        struct timespec t = from_ns(unfake(c, to_ns(req)));
        return real_clock_nanosleep(c, flags, &t, NULL);
    }
    struct timespec t = shorter(req), left = { 0, 0 };
    int r = real_clock_nanosleep(c, flags, &t, &left);
    if (r != 0) longer_rest(rem, &left);
    return r;
}

int usleep(useconds_t us)
{
    REAL(usleep);
    return real_usleep(factor > 1 ? us / factor : us);
}

unsigned int sleep(unsigned int s)
{
    REAL(sleep);
    REAL(nanosleep);
    if (factor <= 1) return real_sleep(s);
    struct timespec req = from_ns((int64_t)s * NSEC / factor), left = { 0, 0 };
    if (real_nanosleep(&req, &left) == 0) return 0;
    return (unsigned int)((to_ns(&left) * factor + NSEC - 1) / NSEC);
}

int poll(struct pollfd *fds, nfds_t n, int ms)
{
    REAL(poll);
    return real_poll(fds, n, factor > 1 ? shorter_ms(ms) : ms);
}

int ppoll(struct pollfd *fds, nfds_t n, const struct timespec *tmo, const sigset_t *mask)
{
    REAL(ppoll);
    if (factor <= 1 || !tmo) return real_ppoll(fds, n, tmo, mask);
    struct timespec t = shorter(tmo);
    return real_ppoll(fds, n, &t, mask);
}

int select(int n, fd_set *r, fd_set *w, fd_set *e, struct timeval *tv)
{
    REAL(select);
    if (factor <= 1 || !tv) return real_select(n, r, w, e, tv);
    int64_t us = (tv->tv_sec * 1000000LL + tv->tv_usec) / factor;
    struct timeval t = { us / 1000000, us % 1000000 };
    int ret = real_select(n, r, w, e, &t);
    // Linux leaves the time not waited in the timeval; report it in program time.
    us = (t.tv_sec * 1000000LL + t.tv_usec) * factor;
    tv->tv_sec = us / 1000000;
    tv->tv_usec = us % 1000000;
    return ret;
}

int pselect(int n, fd_set *r, fd_set *w, fd_set *e, const struct timespec *tmo,
            const sigset_t *mask)
{
    REAL(pselect);
    if (factor <= 1 || !tmo) return real_pselect(n, r, w, e, tmo, mask);
    struct timespec t = shorter(tmo);
    return real_pselect(n, r, w, e, &t, mask);
}

int epoll_wait(int fd, struct epoll_event *ev, int max, int ms)
{
    REAL(epoll_wait);
    return real_epoll_wait(fd, ev, max, factor > 1 ? shorter_ms(ms) : ms);
}

int epoll_pwait(int fd, struct epoll_event *ev, int max, int ms, const sigset_t *mask)
{
    REAL(epoll_pwait);
    return real_epoll_pwait(fd, ev, max, factor > 1 ? shorter_ms(ms) : ms, mask);
}

int pthread_cond_timedwait(pthread_cond_t *restrict cv, pthread_mutex_t *restrict m,
                           const struct timespec *restrict abs)
{
    REAL(pthread_cond_timedwait);
    if (factor <= 1) return real_pthread_cond_timedwait(cv, m, abs);
    struct timespec t = from_ns(unfake(guess_clock(abs), to_ns(abs)));
    return real_pthread_cond_timedwait(cv, m, &t);
}

int pthread_cond_clockwait(pthread_cond_t *restrict cv, pthread_mutex_t *restrict m,
                           clockid_t c, const struct timespec *restrict abs)
{
    REAL(pthread_cond_clockwait);
    if (!scaled(c)) return real_pthread_cond_clockwait(cv, m, c, abs);
    struct timespec t = from_ns(unfake(c, to_ns(abs)));
    return real_pthread_cond_clockwait(cv, m, c, &t);
}

int pthread_mutex_timedlock(pthread_mutex_t *restrict m, const struct timespec *restrict abs)
{
    REAL(pthread_mutex_timedlock);
    if (factor <= 1) return real_pthread_mutex_timedlock(m, abs);
    struct timespec t = from_ns(unfake(CLOCK_REALTIME, to_ns(abs)));
    return real_pthread_mutex_timedlock(m, &t);
}

int sem_timedwait(sem_t *restrict s, const struct timespec *restrict abs)
{
    REAL(sem_timedwait);
    if (factor <= 1) return real_sem_timedwait(s, abs);
    struct timespec t = from_ns(unfake(CLOCK_REALTIME, to_ns(abs)));
    return real_sem_timedwait(s, &t);
}

int timerfd_settime(int fd, int flags, const struct itimerspec *v, struct itimerspec *old)
{
    REAL(timerfd_settime);
    if (factor <= 1 || !v) return real_timerfd_settime(fd, flags, v, old);
    struct itimerspec t = *v;
    t.it_interval = shorter(&v->it_interval);
    if (v->it_value.tv_sec || v->it_value.tv_nsec) {
        t.it_value = (flags & TFD_TIMER_ABSTIME)
                         ? from_ns(unfake(guess_clock(&v->it_value), to_ns(&v->it_value)))
                         : shorter(&v->it_value);
        if (!t.it_value.tv_sec && !t.it_value.tv_nsec) t.it_value.tv_nsec = 1;
    }
    return real_timerfd_settime(fd, flags, &t, old);
}
