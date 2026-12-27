/* Memory that's written over when it's let go of. */
#include <stdlib.h>
#include <string.h>
#include "sqlite3.h"

/* So that the compiler can't leave the writing out, because nobody reads it. */
static void wipe(void *p, size_t n) {
  memset(p, 0, n);
  __asm__ __volatile__("" : : "r"(p) : "memory");
}

#ifdef __GLIBC__
#include <malloc.h>

/* With glibc the whole program gets another free(), so this counts for Blood, SQLite and zstd alike. */
extern void __libc_free(void *);
extern void *__libc_realloc(void *, size_t);

/* Something big comes straight from the system and goes back to it, where nobody gets to see it again. */
static int is_mapped(void *p) { return (int)(((size_t *)p)[-1] & 2); }

void free(void *p) {
  if (p && !is_mapped(p)) wipe(p, malloc_usable_size(p));
  __libc_free(p);
}

void *realloc(void *p, size_t n) {
  if (!p || !n || is_mapped(p)) return __libc_realloc(p, n);
  size_t had = malloc_usable_size(p);
  if (n <= had && n > had / 2) return p;
  void *to = malloc(n);
  if (!to) return 0;
  memcpy(to, p, had < n ? had : n);
  free(p);
  return to;
}

static void set_up(void) {
  /* Every time something big is let go of, glibc starts to keep even bigger things for later, and with a thread for every core
     that adds up to a lot. This makes it stay with one size. */
  mallopt(M_TRIM_THRESHOLD, 64 << 20);
  mallopt(M_MMAP_THRESHOLD, 256 << 10);
}
#else
/* Elsewhere only SQLite needs this, Blood does its own. The size is kept in front, because SQLite doesn't say it. */
#define HEAD 16

static int size(void *p) { return p ? (int)*(size_t *)((char *)p - HEAD) : 0; }
static void *get(int n) {
  size_t *p = malloc((size_t)n + HEAD);
  if (!p) return 0;
  *p = (size_t)n;
  return (char *)p + HEAD;
}
static void let_go(void *p) {
  if (!p) return;
  char *all = (char *)p - HEAD;
  wipe(all, (size_t)size(p) + HEAD);
  free(all);
}
static void *resize(void *p, int n) {
  void *to = get(n);
  if (!to) return 0;
  int had = size(p);
  memcpy(to, p, (size_t)(had < n ? had : n));
  let_go(p);
  return to;
}
static int round_up(int n) { return (n + 7) & ~7; }
static int begin(void *x) { (void)x; return SQLITE_OK; }
static void end(void *x) { (void)x; }

static void set_up(void) {
  static const sqlite3_mem_methods methods = {get, let_go, resize, size, round_up, begin, end, 0};
  sqlite3_config(SQLITE_CONFIG_MALLOC, &methods);
}
#endif

/* Has to come before anything opens a database. */
int slayer_wipe_memory(void) {
  set_up();
  /* Counting memory means that all threads wait for each other, and nobody reads the numbers. */
  return sqlite3_config(SQLITE_CONFIG_MEMSTATUS, 0);
}
