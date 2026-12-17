#ifndef _AIRLIB_SYS_SELECT_H
#define _AIRLIB_SYS_SELECT_H
#include <sys/types.h>
#include <time.h>
int select(int, void *, void *, void *, struct timeval *);
#endif
