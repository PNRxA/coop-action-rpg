// LD_PRELOAD shim for the capture runs: the clocks the game reads go by drawn frames (1/60 s
// each) from a fixed start, not by the wall. Moving platforms, vents, gusts, world events and
// drifting clouds use those clocks, so without it every launch (and every slow frame of a
// recorded clip) shows them elsewhere.
//   gcc -O2 -shared -fPIC -o frameclock.so frameclock.c -ldl -lpthread
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static _Atomic long frames, calls;
static struct timespec mono0;
static long unix0 = 1750000000;
static double fps = 60.0;
static void (*real_swap)(void *, unsigned long);
static void *(*real_dlsym)(void *, const char *);

__attribute__((constructor)) static void init(void) {
  const char *s = getenv("FRAMECLOCK_UNIX"), *f = getenv("FRAMECLOCK_FPS");
  if (s) unix0 = atol(s);
  if (f) fps = atof(f);
  syscall(SYS_clock_gettime, CLOCK_MONOTONIC, &mono0);
}

static void at_frame(struct timespec *t, long sec, long nsec) {
  double e = frames / fps;
  // (A microsecond a call: time never stands quite still.)
  nsec += (long)((e - (long)e) * 1e9) + (atomic_fetch_add(&calls, 1) % 10000) * 1000;
  t->tv_sec = sec + (long)e + nsec / 1000000000;
  t->tv_nsec = nsec % 1000000000;
}

int clock_gettime(clockid_t c, struct timespec *t) {
  if (c == CLOCK_REALTIME || c == CLOCK_REALTIME_COARSE) {
    at_frame(t, unix0, 0);
    return 0;
  }
  // Only the main thread: others wait on the real one.
  if ((c == CLOCK_MONOTONIC || c == CLOCK_MONOTONIC_RAW) && syscall(SYS_gettid) == getpid()) {
    at_frame(t, 1000, 0);
    return 0;
  }
  return syscall(SYS_clock_gettime, c, t);
}

int gettimeofday(struct timeval *tv, void *tz) {
  struct timespec t;
  at_frame(&t, unix0, 0);
  tv->tv_sec = t.tv_sec;
  tv->tv_usec = t.tv_nsec / 1000;
  return 0;
}

time_t time(time_t *out) {
  struct timespec t;
  at_frame(&t, unix0, 0);
  if (out) *out = t.tv_sec;
  return t.tv_sec;
}

static void swap(void *dpy, unsigned long win) {
  real_swap(dpy, win);
  frames++;
  calls = 0;
}

static void *(*real_gpa)(const unsigned char *);
static void *gpa(const unsigned char *n) {
  void *p = real_gpa(n);
  if (p && !strcmp((const char *)n, "glXSwapBuffers")) {
    real_swap = (void (*)(void *, unsigned long))p;
    return (void *)swap;
  }
  return p;
}

void *dlsym(void *h, const char *n) {
  if (!real_dlsym) real_dlsym = (void *(*)(void *, const char *))dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.2.5");
  void *p = real_dlsym(h, n);
  if (p && !strcmp(n, "glXSwapBuffers")) {
    real_swap = (void (*)(void *, unsigned long))p;
    return (void *)swap;
  }
  if (p && (!strcmp(n, "glXGetProcAddressARB") || !strcmp(n, "glXGetProcAddress"))) {
    real_gpa = (void *(*)(const unsigned char *))p;
    return (void *)gpa;
  }
  return p;
}
