#ifndef _AIRLIB_SYS_TIME_H
#define _AIRLIB_SYS_TIME_H
#include <time.h>
int gettimeofday(struct timeval *, void *);
int settimeofday(const struct timeval *, const void *);
#endif
