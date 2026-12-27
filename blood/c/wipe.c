/* Memory for SQLite that's written over when it's let go of. The size is kept in front, because SQLite doesn't say it. */
#include <stdlib.h>
#include <string.h>
#include "sqlite3.h"

#define HEAD 16

static void *get(int n) {
  size_t *p = malloc((size_t)n + HEAD);
  if (!p) return 0;
  *p = (size_t)n;
  return (char *)p + HEAD;
}
static int size(void *p) { return p ? (int)*(size_t *)((char *)p - HEAD) : 0; }
static void let_go(void *p) {
  if (!p) return;
  char *all = (char *)p - HEAD;
  memset(all, 0, (size_t)size(p) + HEAD);
  /* So that the compiler can't leave the writing out. */
  __asm__ __volatile__("" : : "r"(all) : "memory");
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

/* Has to come before anything opens a database. */
int slayer_wipe_sqlite(void) {
  static const sqlite3_mem_methods methods = {get, let_go, resize, size, round_up, begin, end, 0};
  sqlite3_config(SQLITE_CONFIG_MALLOC, &methods);
  /* Counting memory means that all threads wait for each other, and nobody reads the numbers. */
  return sqlite3_config(SQLITE_CONFIG_MEMSTATUS, 0);
}
