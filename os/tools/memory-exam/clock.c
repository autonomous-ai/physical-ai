/* For one test alone: the wall clock stands where the file says (ms since 1970), all other clocks run as they do. */
#include <fcntl.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
static volatile unsigned long long *at;
__attribute__((constructor)) static void begin(void) {
  const char *p = getenv("EXAM_CLOCK");
  int f = p ? open(p, O_RDONLY) : -1;
  if (f >= 0) { void *m = mmap(0, 8, PROT_READ, MAP_SHARED, f, 0); if (m != MAP_FAILED) at = m; close(f); }
}
static int my_gettime(clockid_t id, struct timespec *t) {
  if (id == CLOCK_REALTIME && at) { unsigned long long n = *at; t->tv_sec = n / 1000; t->tv_nsec = (n % 1000) * 1000000; return 0; }
  return clock_gettime(id, t);
}
static int my_day(struct timeval *t, void *z) {
  if (at && t) { unsigned long long n = *at; t->tv_sec = n / 1000; t->tv_usec = (n % 1000) * 1000; return 0; }
  return gettimeofday(t, z);
}
__attribute__((used, section("__DATA,__interpose"))) static struct { const void *a, *b; } i[] = {
  {(const void *)my_gettime, (const void *)clock_gettime}, {(const void *)my_day, (const void *)gettimeofday}};
